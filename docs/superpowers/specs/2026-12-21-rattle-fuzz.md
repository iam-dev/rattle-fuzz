# RattleFuzz design

Ship a Rust executable named rf for trusted Rattle projects. Keep typed properties in Rattle. Generate test-only zero-argument wrappers from JSON and use the pinned stock harness. A fresh process receives a current ID followed by rf1 and decimal arguments. Only a matching RF1 reply and status count.

Support unit smoke runs, bounded integer properties, byte-vector invariants, and replay. Preserve original failures before confirmation. Reduce only repeatable explicit failures. Warn across rebuilds and reject schema drift. Keep coverage and panic reduction out of scope. Use a portable harness for runner tests and a separate native trial to assess proofs and performance.
