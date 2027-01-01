use super::Pack;

#[derive(Clone)]
pub struct ErrorSink {
    pub overrides: Option<std::sync::Arc<DiagnosticOverrides>>,
    pub channel: super::PackChannel,
}

impl From<super::PackChannel> for ErrorSink {
    fn from(channel: super::PackChannel) -> Self {
        Self {
            overrides: None,
            channel,
        }
    }
}

impl ErrorSink {
    pub fn push(&mut self, pack: impl Into<Pack>) {
        let mut pack = pack.into();
        if pack.is_empty() {
            return;
        }

        if let Some(overrides) = &self.overrides {
            for diag in &mut pack.diags {
                if let Some(new_severity) = diag
                    .diag
                    .code
                    .as_deref()
                    .map(|code| overrides.get(code, diag.diag.severity))
                {
                    diag.diag.severity = new_severity;
                }
            }
        }

        self.channel.send(pack).unwrap();
    }
}

use super::Severity;

/// Each diagnostic will have a default severity, but these can be overridden
/// by the user via the CLI so that eg. warnings can be made into errors on CI
pub struct DiagnosticOverrides {
    pub code_overrides: std::collections::BTreeMap<&'static str, Severity>,
    pub level_overrides: Vec<(Severity, Severity)>,
}

impl DiagnosticOverrides {
    #[inline]
    fn get(&self, name: &str, severity: Severity) -> Severity {
        if let Some(&code_severity) = self.code_overrides.get(name) {
            return code_severity;
        }

        self.level_overrides
            .iter()
            .find_map(|(input, output)| {
                if *input == severity {
                    Some(*output)
                } else {
                    None
                }
            })
            .unwrap_or(severity)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn code_override_takes_precedence_over_level_override() {
        let mut code_overrides = std::collections::BTreeMap::new();
        code_overrides.insert("duplicate", Severity::Warning);
        code_overrides.insert("unmatched-skip", Severity::Warning);

        let deny_warnings = DiagnosticOverrides {
            code_overrides: code_overrides.clone(),
            level_overrides: vec![(Severity::Warning, Severity::Error)],
        };
        assert_eq!(
            deny_warnings.get("duplicate", Severity::Error),
            Severity::Warning
        );
        assert_eq!(
            deny_warnings.get("unmatched-skip", Severity::Warning),
            Severity::Warning
        );
        assert_eq!(
            deny_warnings.get("other-warning", Severity::Warning),
            Severity::Error
        );
        assert_eq!(
            deny_warnings.get("other-note", Severity::Note),
            Severity::Note
        );

        let allow_warnings = DiagnosticOverrides {
            code_overrides,
            level_overrides: vec![(Severity::Warning, Severity::Note)],
        };
        assert_eq!(
            allow_warnings.get("duplicate", Severity::Error),
            Severity::Warning
        );
        assert_eq!(
            allow_warnings.get("other-warning", Severity::Warning),
            Severity::Note
        );
    }
}
