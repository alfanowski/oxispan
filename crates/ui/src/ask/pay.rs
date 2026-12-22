use ferrux_protocol::Answer;

use super::{Outcome, Request, Sealed, status};

/// Ask for payment through the system's wallet.
#[derive(Clone, Debug)]
pub struct Pay {
    merchant: String,
    label: String,
    amount: f64,
    currency: String,
}

/// Asks for `amount` in `currency` for `label`, under `merchant`.
///
/// # Panics
///
/// When `amount` is not finite or is negative.
#[must_use]
pub fn pay(
    merchant: impl Into<String>,
    label: impl Into<String>,
    amount: f64,
    currency: impl Into<String>,
) -> Pay {
    assert!(
        amount.is_finite() && amount >= 0.0,
        "a payment is a finite, non-negative amount"
    );
    Pay {
        merchant: merchant.into(),
        label: label.into(),
        amount,
        currency: currency.into(),
    }
}

impl Sealed for Pay {}

impl Request for Pay {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::Pay {
            merchant: self.merchant.clone(),
            label: self.label.clone(),
            amount: self.amount,
            currency: self.currency.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}
