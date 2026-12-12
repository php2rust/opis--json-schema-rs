//! Keyword validators: `PragmaKeywordValidator` and the chain.
//!
//! `PragmaKeywordValidator` runs the `$pragma`
//! handlers around the rest of the chain. Upstream's chain links
//! (`next()`, `setNext()`, `AbstractKeywordValidator`) and the
//! `CallbackKeywordValidator` an object schema appends are
//! [`run_chain`] here: a list of validators and the closure that ends it.
//!
//! Upstream: opis/json-schema src/KeywordValidators/AbstractKeywordValidator.php
//! Upstream: opis/json-schema src/KeywordValidators/CallbackKeywordValidator.php
//! Upstream: opis/json-schema src/KeywordValidators/PragmaKeywordValidator.php

#![expect(
    clippy::disallowed_types,
    reason = "schemas, keywords, parsers and resolvers are PHP objects: every holder shares one instance"
)]

use std::sync::Arc;

use crate::schema::{KeywordValidator, Next, Pragma, Validation};
use crate::validation_context::ValidationContext;

/// Runs `validators[0]` with the rest of the chain as its `next`; the
/// last one gets `last` (`None` where upstream's chain ends without a
/// callback).
pub fn run_chain(
    validators: &[Arc<dyn KeywordValidator>],
    context: &mut ValidationContext,
    last: Option<Next<'_>>,
) -> Validation {
    match validators.split_first() {
        None => last.map_or(Ok(None), |f| f(context)),
        Some((first, [])) => first.validate(context, last),
        Some((first, rest)) => {
            let next = |c: &mut ValidationContext| run_chain(rest, c, last);
            first.validate(context, Some(&next))
        }
    }
}

/// `PragmaKeywordValidator`.
#[derive(Debug)]
pub struct PragmaKeywordValidator {
    pragmas: Vec<Arc<dyn Pragma>>,
}

impl PragmaKeywordValidator {
    /// `new PragmaKeywordValidator($pragmas)`.
    pub const fn new(pragmas: Vec<Arc<dyn Pragma>>) -> Self {
        Self { pragmas }
    }
}

impl KeywordValidator for PragmaKeywordValidator {
    fn validate(&self, context: &mut ValidationContext, next: Option<Next<'_>>) -> Validation {
        let Some(next) = next else {
            return Ok(None);
        };
        if self.pragmas.is_empty() {
            return next(context);
        }
        let mut data = Vec::with_capacity(self.pragmas.len());
        for handler in &self.pragmas {
            data.push(handler.enter(context)?);
        }
        let error = next(context)?;
        for (handler, state) in self.pragmas.iter().zip(data).rev() {
            handler.leave(context, state)?;
        }
        Ok(error)
    }
}
