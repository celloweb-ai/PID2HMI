//! Métricas reais de qualidade para revisão de engenharia no `pid-desktop`.

use crate::domain::{self, Catalog, Mapping, Project};
use serde::Serialize;
use std::collections::BTreeSet;

/// Classificação de conflitos ou pendências de unidade de engenharia.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UnitConflictKind {
    /// Unidade atribuída não pertence ao catálogo atual ou diverge da grafia canônica.
    UnknownOrNonCanonical {
        assigned: String,
        canonical: Option<String>,
    },
    /// Registro HMI ativo contém múltiplas unidades distintas para a mesma tag.
    RegistryAmbiguity { units: Vec<String> },
    /// Unidade atribuída ao instrumento diverge das unidades ativas do registro para `(tag, function)`.
    RegistryMismatch {
        assigned: String,
        registry_units: Vec<String>,
    },
    /// Instrumento aceito sem unidade de engenharia especificada.
    MissingUnitOnAccepted,
    /// Unidade de pressão ambígua (`bar`) em instrumento não diferencial (especificar `barg` ou `bara`).
    AmbiguousPressureUnit { assigned: String },
}

/// Conflito ou alerta de unidade associado a um instrumento do projeto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnitConflict {
    pub index: usize,
    pub tag: String,
    pub function: String,
    pub kind: UnitConflictKind,
}

/// Tag órfã (sem função HMI vinculada).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OrphanTag {
    pub index: usize,
    pub tag: String,
    pub layer: String,
    /// `true` quando há registro CSV carregado, porém sem nenhuma linha ativa para esta tag.
    pub missing_in_registry: bool,
}

/// Resumo calculado de qualidade do projeto atual.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct QualityReport {
    pub total: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub pending: usize,
    pub structural_pending_count: usize,
    pub mapped: usize,
    pub registry_loaded: bool,
    pub orphans: Vec<OrphanTag>,
    pub orphans_missing_in_registry: usize,
    pub unit_conflicts: Vec<UnitConflict>,
    pub hmi_compliance: pid_tags::HmiComplianceReport,
}

impl QualityReport {
    /// Calcula métricas de qualidade a partir do projeto, registro HMI, catálogo de unidades
    /// e perfil Honeywell Experion PKS / ASM / ISA-101 (`experion_asm_rules.json`).
    pub fn compute(project: &Project, registry: &[Mapping], catalog: &Catalog) -> Self {
        let mut report = Self {
            total: project.instruments.len(),
            structural_pending_count: crate::export::count_structural_pending_inclusions(project),
            registry_loaded: !registry.is_empty(),
            ..Self::default()
        };

        for (index, inst) in project.instruments.iter().enumerate() {
            match inst.decision {
                domain::ReviewDecision::Accepted => report.accepted += 1,
                domain::ReviewDecision::Rejected => {
                    report.rejected += 1;
                    // Tags rejeitadas pelo engenheiro estão fora do escopo de exportação e
                    // não devem gerar órfãs nem conflitos de unidade falsos (`AUD-M03`).
                    continue;
                }
                domain::ReviewDecision::Pending => report.pending += 1,
            }

            let active_rows = domain::candidates(&inst.tag, registry);
            let active_units: Vec<String> = active_rows
                .iter()
                .filter(|m| !m.unit_canonical.is_empty())
                .map(|m| m.unit_canonical.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();

            if inst.function.is_empty() {
                let missing_in_registry = report.registry_loaded && active_rows.is_empty();
                if missing_in_registry {
                    report.orphans_missing_in_registry += 1;
                }
                report.orphans.push(OrphanTag {
                    index,
                    tag: inst.tag.clone(),
                    layer: inst.layer.clone(),
                    missing_in_registry,
                });
            } else {
                report.mapped += 1;
            }

            if !inst.unit.is_empty() {
                let unit_trim = inst.unit.trim();
                let (_, pref, _) = pid_pipeline::extract_isa_parts(&inst.tag);
                let is_diff_pressure = pref.starts_with("PD") || pref.starts_with("DP");
                if unit_trim.eq_ignore_ascii_case("bar")
                    && pref.len() >= 2
                    && pref.starts_with('P')
                    && !is_diff_pressure
                {
                    report.unit_conflicts.push(UnitConflict {
                        index,
                        tag: inst.tag.clone(),
                        function: inst.function.clone(),
                        kind: UnitConflictKind::AmbiguousPressureUnit {
                            assigned: unit_trim.to_string(),
                        },
                    });
                }
                match catalog.normalize(&inst.unit) {
                    Some(canonical) if canonical == inst.unit => {}
                    Some(canonical) => {
                        report.unit_conflicts.push(UnitConflict {
                            index,
                            tag: inst.tag.clone(),
                            function: inst.function.clone(),
                            kind: UnitConflictKind::UnknownOrNonCanonical {
                                assigned: inst.unit.clone(),
                                canonical: Some(canonical),
                            },
                        });
                    }
                    None => {
                        report.unit_conflicts.push(UnitConflict {
                            index,
                            tag: inst.tag.clone(),
                            function: inst.function.clone(),
                            kind: UnitConflictKind::UnknownOrNonCanonical {
                                assigned: inst.unit.clone(),
                                canonical: None,
                            },
                        });
                    }
                }
            } else if inst.decision == domain::ReviewDecision::Accepted
                && domain::infer_isa_default_unit(&inst.tag, catalog).is_some()
            {
                report.unit_conflicts.push(UnitConflict {
                    index,
                    tag: inst.tag.clone(),
                    function: inst.function.clone(),
                    kind: UnitConflictKind::MissingUnitOnAccepted,
                });
            }

            if !inst.function.is_empty() && !active_rows.is_empty() {
                let fn_units: Vec<String> = active_rows
                    .iter()
                    .filter(|m| {
                        m.function_tag_norm == inst.function && !m.unit_canonical.is_empty()
                    })
                    .map(|m| m.unit_canonical.clone())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                if !fn_units.is_empty()
                    && !inst.unit.is_empty()
                    && !fn_units.iter().any(|u| u == &inst.unit)
                {
                    report.unit_conflicts.push(UnitConflict {
                        index,
                        tag: inst.tag.clone(),
                        function: inst.function.clone(),
                        kind: UnitConflictKind::RegistryMismatch {
                            assigned: inst.unit.clone(),
                            registry_units: fn_units,
                        },
                    });
                }
            } else if active_units.len() > 1 {
                report.unit_conflicts.push(UnitConflict {
                    index,
                    tag: inst.tag.clone(),
                    function: inst.function.clone(),
                    kind: UnitConflictKind::RegistryAmbiguity {
                        units: active_units,
                    },
                });
            }
        }

        let audit_items: Vec<(String, String, String)> = project
            .instruments
            .iter()
            .filter(|i| i.decision != domain::ReviewDecision::Rejected)
            .map(|i| {
                let func = if i.function.eq_ignore_ascii_case("VALVE") {
                    String::new()
                } else {
                    i.function.clone()
                };
                (i.tag.clone(), func, i.unit.clone())
            })
            .collect();
        report.hmi_compliance =
            pid_tags::default_hmi_rules().audit_instruments(&project.name, &audit_items);

        report
    }

    #[cfg(test)]
    pub fn accepted_pct(&self) -> f64 {
        pct(self.accepted, self.total)
    }

    #[cfg(test)]
    pub fn rejected_pct(&self) -> f64 {
        pct(self.rejected, self.total)
    }

    #[cfg(test)]
    pub fn pending_pct(&self) -> f64 {
        pct(self.pending, self.total)
    }

    #[cfg(test)]
    pub fn mapped_pct(&self) -> f64 {
        pct(self.mapped, self.total)
    }
}

#[cfg(test)]
fn pct(part: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        (part as f64 / total as f64) * 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Instrument;

    fn inst(tag: &str, function: &str, unit: &str, decision: &str) -> Instrument {
        Instrument {
            tag: tag.into(),
            function: function.into(),
            unit: unit.into(),
            description: String::new(),
            alarms: None,
            assignment_source: String::new(),
            decision: decision.into(),
            layer: "INSTRUMENTS".into(),
            handle: "1A".into(),
            x: Some(10.0),
            y: Some(20.0),
            pdf_sources: Vec::new(),
            ..Default::default()
        }
    }

    fn row(tag: &str, function: &str, unit: &str, status: &str) -> Mapping {
        Mapping {
            tag_no_norm: tag.into(),
            function_tag_norm: function.into(),
            unit_canonical: unit.into(),
            description: "demo".into(),
            status: status.into(),
            safety_class: String::new(),
            safety_provenance: String::new(),
        }
    }

    #[test]
    fn counts_decisions_and_orphans() {
        let project = Project {
            name: "process-unit".into(),
            instruments: vec![
                inst("FIT-101", "FI-101", "m3/h", "accepted"),
                inst("PIT-201", "", "", "pending"),
                inst("LIT-301", "", "", "rejected"),
            ],
            ..Default::default()
        };
        let registry = vec![
            row("FIT-101", "FI-101", "m3/h", "active"),
            row("PIT-201", "PI-201", "barg", "active"),
        ];
        let report = QualityReport::compute(&project, &registry, &Catalog::default());

        assert_eq!(report.total, 3);
        assert_eq!(report.accepted, 1);
        assert_eq!(report.rejected, 1);
        assert_eq!(report.pending, 1);
        assert_eq!(report.mapped, 1);
        assert_eq!(report.orphans.len(), 1);
        assert_eq!(report.orphans_missing_in_registry, 0);
        assert!(!report.orphans.iter().any(|o| o.tag == "LIT-301"));
        assert!(report
            .orphans
            .iter()
            .any(|o| o.tag == "PIT-201" && !o.missing_in_registry));
        assert!(report.unit_conflicts.is_empty());
    }

    #[test]
    fn detects_unit_conflicts_catalog_registry_and_missing() {
        let project = Project {
            name: "units".into(),
            instruments: vec![
                inst("PIT-9001-41", "", "", "pending"),
                inst("FIT-101", "FI-101", "xyz_unit", "accepted"),
                inst("TIT-102", "TI-102", "", "accepted"),
                inst("PT-103", "PI-103", "bar", "accepted"),
            ],
            ..Default::default()
        };
        let registry = vec![
            row("PIT-9001-41", "PI-9001-41", "barg", "active"),
            row("PIT-9001-41", "PK-9001-41", "bar/min", "active"),
            row("PT-103", "PI-103", "barg", "active"),
        ];
        let report = QualityReport::compute(&project, &registry, &Catalog::default());

        assert!(report.unit_conflicts.iter().any(|c| {
            c.tag == "PIT-9001-41"
                && matches!(c.kind, UnitConflictKind::RegistryAmbiguity { ref units } if units.len() == 2)
        }));
        assert!(report.unit_conflicts.iter().any(|c| {
            c.tag == "FIT-101"
                && matches!(c.kind, UnitConflictKind::UnknownOrNonCanonical { ref assigned, canonical: None } if assigned == "xyz_unit")
        }));
        assert!(report.unit_conflicts.iter().any(|c| {
            c.tag == "TIT-102" && matches!(c.kind, UnitConflictKind::MissingUnitOnAccepted)
        }));
        assert!(report.unit_conflicts.iter().any(|c| {
            c.tag == "PT-103"
                && matches!(c.kind, UnitConflictKind::RegistryMismatch { ref assigned, .. } if assigned == "bar")
        }));
        assert!(report.unit_conflicts.iter().any(|c| {
            c.tag == "PT-103"
                && matches!(c.kind, UnitConflictKind::AmbiguousPressureUnit { ref assigned } if assigned == "bar")
        }));
    }

    #[test]
    fn empty_project_has_zero_percentages() {
        let report = QualityReport::compute(&Project::default(), &[], &Catalog::default());
        assert_eq!(report.total, 0);
        assert_eq!(report.accepted_pct(), 0.0);
        assert_eq!(report.rejected_pct(), 0.0);
        assert_eq!(report.pending_pct(), 0.0);
        assert_eq!(report.mapped_pct(), 0.0);
    }
}
