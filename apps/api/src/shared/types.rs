use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Currency {
    IRR,   // Iranian Rial
    IRT,   // Toman
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Money {
    pub amount_in_tomans: i64,
}

impl Money {
    pub fn from_tomans(amount: i64) -> Self {
        Self { amount_in_tomans: amount }
    }

    pub fn from_rials(amount: i64) -> Self {
        Self { amount_in_tomans: amount / 10 }
    }

    pub fn as_rials(&self) -> i64 {
        self.amount_in_tomans * 10
    }

    pub fn format_persian_tomans(&self) -> String {
        format!("{} تومان", self.amount_in_tomans)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Score(f64);

impl Score {
    pub fn new(value: f64) -> Result<Self, &'static str> {
        if (0.0..=100.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err("Score must be between 0.0 and 100.0")
        }
    }

    pub fn value(&self) -> f64 {
        self.0
    }
}
