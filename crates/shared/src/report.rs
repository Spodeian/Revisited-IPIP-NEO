//! The results as rows: every meta-trait, its traits and their facets, in display order.

use crate::{
    Aspect, MetaTrait, NormParameters, NormSet, QuestionnaireState, SavedProfileSnapshot,
    ScoreAccumulator, SnapshotConstructScore,
};

/// Where a construct sits in the hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// One of the 3 meta-traits.
    Meta,
    /// One of the 6 traits.
    Trait,
    /// One of the 28 facets.
    Facet,
}

impl Level {
    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Meta => "Meta-trait",
            Self::Trait => "Trait",
            Self::Facet => "Facet",
        }
    }

    /// Standard errors each side of the score for this level's interval (3σ, 2σ, 1σ).
    #[must_use]
    pub const fn sigmas(self) -> f32 {
        match self {
            Self::Meta => 3.0,
            Self::Trait => 2.0,
            Self::Facet => 1.0,
        }
    }
}

/// One construct's current score.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    /// Hierarchy level.
    pub level: Level,
    /// Display name, which is also the key in saved snapshots.
    pub name: &'static str,
    /// What the construct describes.
    pub description: &'static str,
    /// Score accumulator.
    pub acc: ScoreAccumulator,
    /// Norms for the percentile estimate.
    pub norms: NormParameters,
}

impl Row {
    fn new(
        level: Level,
        aspect: impl Aspect,
        acc: Option<&ScoreAccumulator>,
        norms: NormParameters,
    ) -> Self {
        Self {
            level,
            name: aspect.display_name(),
            description: aspect.description(),
            acc: acc.copied().unwrap_or_default(),
            norms,
        }
    }

    /// The interval around the score, within [-1, 1].
    #[must_use]
    pub fn interval(&self) -> Option<(f32, f32)> {
        let score = self.acc.normalized_score()?;
        let half = self.acc.standard_error().unwrap_or(0.0) * self.level.sigmas();
        Some(((score - half).max(-1.0), (score + half).min(1.0)))
    }

    /// This construct's score in `snapshot`.
    #[must_use]
    pub fn baseline(&self, snapshot: &SavedProfileSnapshot) -> Option<f32> {
        let scores: &[SnapshotConstructScore] = match self.level {
            Level::Meta => &snapshot.meta_scores,
            Level::Trait => &snapshot.trait_scores,
            Level::Facet => &snapshot.facet_scores,
        };
        scores
            .iter()
            .find(|s| s.name == self.name)
            .and_then(|s| s.normalized_score)
    }
}

/// Every construct, each meta-trait followed by its traits and each trait by its facets.
#[must_use]
pub fn rows(state: &QuestionnaireState) -> Vec<Row> {
    let norms = NormSet::theoretical_tga();
    let mut rows = Vec::with_capacity(37);
    for meta in MetaTrait::ALL {
        rows.push(Row::new(
            Level::Meta,
            meta,
            state.meta_trait_acc.get(&meta),
            norms.for_meta_trait(meta),
        ));
        for domain in meta.child_traits() {
            rows.push(Row::new(
                Level::Trait,
                domain,
                state.trait_acc.get(&domain),
                norms.for_trait(domain),
            ));
            for facet in domain.child_facets() {
                rows.push(Row::new(
                    Level::Facet,
                    facet,
                    state.facet_acc.get(&facet),
                    norms.for_facet(facet),
                ));
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppState, Response};

    #[test]
    fn rows_cover_the_hierarchy_and_match_snapshots() {
        let mut app = AppState::default();
        assert!(
            rows(&app.questionnaire)
                .iter()
                .all(|r| r.interval().is_none())
        );
        for i in 0..app.questionnaire.total_questions() {
            app.questionnaire.answer_question(i, Response::Agree);
        }
        let snapshot = app.record_profile_snapshot("a", "b");
        let all = rows(&app.questionnaire);
        let count = |level| all.iter().filter(|r| r.level == level).count();
        assert_eq!(
            (count(Level::Meta), count(Level::Trait), count(Level::Facet)),
            (3, 6, 28)
        );
        for row in &all {
            let (low, high) = row.interval().unwrap();
            let score = row.acc.normalized_score().unwrap();
            assert!(-1.0 <= low && low <= score && score <= high && high <= 1.0);
            assert_eq!(row.baseline(&snapshot), Some(score), "{}", row.name);
            assert!(!row.level.label().is_empty() && !row.description.is_empty());
        }
    }
}
