//! No code: a development dependency of every crate, whose manifest asks shared libraries for the features the whole
//! workspace gives them, so that the tests of one crate build on the libraries the others left (`docs/testing.md`, Build).
