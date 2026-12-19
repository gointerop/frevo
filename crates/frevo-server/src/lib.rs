//! Frevo server: the start-up of the `frevo` binary and, as later tasks of
//! `add-server-skeleton` add them, its HTTP surface (design.md section 2).
#![forbid(unsafe_code)]

pub mod accesslog;
pub mod address;
mod backtrack;
pub mod capability;
pub mod cors;
pub mod error;
pub mod listen;
pub mod negotiate;
pub mod params;
pub mod pipeline;
pub mod respond;
pub mod route;
pub mod start;
