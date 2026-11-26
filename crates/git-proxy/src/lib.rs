//! Transparent smart-HTTP Git proxy: reads the ref commands of a push, applies the ref policy,
//! forwards the stream upstream with the credential added. The only holder of GitHub tokens
//! besides the broker's forge module.
