//! Unified language matcher abstraction [`LanguageMatcher`] and multi-preference negotiation strategies (shared contract between `core` and `valid`).

#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
use alloc::vec::Vec;

/// Negotiation strategy for multi-preference requested language lists.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PreferenceStrategy {
    /// Evaluates requested preferences strictly in order: the first preference that matches any candidate wins immediately (ties among candidates go to the earliest candidate).
    #[default]
    FirstMatchingPreference,
    /// Evaluates all preference-candidate pairs: selects the highest overall score, breaking ties by earliest preference and then earliest candidate.
    BestOverallScore,
}

/// Result of a single-request match (borrows the matched candidate with zero copying; `Clone` / `Copy` depend only on score type `S`, not `A: Copy`).
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct MatchResult<'a, A, S> {
    /// Reference to the matched candidate.
    pub candidate: &'a A,
    /// Index of the matched candidate in the input slice.
    pub candidate_index: usize,
    /// Strongly typed match score produced by the matcher (higher means a better match).
    pub score: S,
}

impl<A, S: Clone> Clone for MatchResult<'_, A, S> {
    #[inline]
    fn clone(&self) -> Self {
        Self {
            candidate: self.candidate,
            candidate_index: self.candidate_index,
            score: self.score.clone(),
        }
    }
}

impl<A, S: Copy> Copy for MatchResult<'_, A, S> {}

/// Result of multi-preference negotiation (records both the matched preference index and candidate index; `Clone` / `Copy` depend only on score type `S`).
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct PriorityMatchResult<'a, A, S> {
    /// Reference to the matched candidate.
    pub candidate: &'a A,
    /// Index of the matched candidate in the input slice.
    pub candidate_index: usize,
    /// Index of the requested preference in the priority list that produced this match.
    pub requested_index: usize,
    /// Strongly typed match score produced by the matcher.
    pub score: S,
}

impl<A, S: Clone> Clone for PriorityMatchResult<'_, A, S> {
    #[inline]
    fn clone(&self) -> Self {
        Self {
            candidate: self.candidate,
            candidate_index: self.candidate_index,
            requested_index: self.requested_index,
            score: self.score.clone(),
        }
    }
}

impl<A, S: Copy> Copy for PriorityMatchResult<'_, A, S> {}

/// Unified language tag matcher trait (implemented by both the knowledge-free [`StructuralMatcher`](super::StructuralMatcher) and knowledge-backed matchers).
///
/// Contract:
/// - [`score`](Self::score) returns `None` to reject a match, or `Some(score)` for an acceptable match.
/// - [`Ord`] on `Self::Score` must strictly obey "greater is better".
/// - Tie-breaking is deterministic and platform-independent: highest score wins, and ties go to the earliest element.
pub trait LanguageMatcher<R: ?Sized, A: ?Sized> {
    /// Match score type (greater means a better match).
    type Score: Copy + Eq + Ord;

    /// Computes the match score between a single requested tag and an available candidate; returns `None` if incompatible.
    #[must_use]
    fn score(&self, requested: &R, available: &A) -> Option<Self::Score>;

    /// Selects the best match from a slice of candidates without heap allocation (highest score wins; ties go to the smallest index).
    #[must_use]
    fn select_best<'a>(
        &self,
        requested: &R,
        available: &'a [A],
    ) -> Option<MatchResult<'a, A, Self::Score>>
    where
        A: Sized,
    {
        let mut best: Option<MatchResult<'a, A, Self::Score>> = None;
        for (idx, candidate) in available.iter().enumerate() {
            let Some(score) = self.score(requested, candidate) else {
                continue;
            };
            let is_better = match best {
                Some(ref cur) => score > cur.score,
                None => true,
            };
            if is_better {
                best = Some(MatchResult {
                    candidate,
                    candidate_index: idx,
                    score,
                });
            }
        }
        best
    }

    /// Negotiates the best match for a list of user preferences against available candidates without heap allocation.
    #[must_use]
    fn select_best_for_preferences<'a>(
        &self,
        requested_list: &[R],
        available: &'a [A],
        strategy: PreferenceStrategy,
    ) -> Option<PriorityMatchResult<'a, A, Self::Score>>
    where
        R: Sized,
        A: Sized,
    {
        match strategy {
            PreferenceStrategy::FirstMatchingPreference => {
                for (req_idx, requested) in requested_list.iter().enumerate() {
                    if let Some(m) = self.select_best(requested, available) {
                        return Some(PriorityMatchResult {
                            candidate: m.candidate,
                            candidate_index: m.candidate_index,
                            requested_index: req_idx,
                            score: m.score,
                        });
                    }
                }
                None
            }
            PreferenceStrategy::BestOverallScore => {
                let mut best: Option<PriorityMatchResult<'a, A, Self::Score>> = None;
                for (req_idx, requested) in requested_list.iter().enumerate() {
                    let Some(m) = self.select_best(requested, available) else {
                        continue;
                    };
                    let is_better = match best {
                        Some(ref cur) => m.score > cur.score,
                        None => true,
                    };
                    if is_better {
                        best = Some(PriorityMatchResult {
                            candidate: m.candidate,
                            candidate_index: m.candidate_index,
                            requested_index: req_idx,
                            score: m.score,
                        });
                    }
                }
                best
            }
        }
    }

    /// Returns all compatible candidates sorted by descending match score (ties preserve ascending input slice index).
    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    #[must_use]
    fn rank<'a>(&self, requested: &R, available: &'a [A]) -> Vec<MatchResult<'a, A, Self::Score>>
    where
        A: Sized,
    {
        let mut results: Vec<MatchResult<'a, A, Self::Score>> = available
            .iter()
            .enumerate()
            .filter_map(|(idx, candidate)| {
                self.score(requested, candidate).map(|score| MatchResult {
                    candidate,
                    candidate_index: idx,
                    score,
                })
            })
            .collect();
        results.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.candidate_index.cmp(&b.candidate_index))
        });
        results
    }
}
