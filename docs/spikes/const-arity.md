# Const-derived argument bounds

Builtin argument counts now derive at compile time from the same typed `SignatureParameter` descriptors used by checking and editor help. A private bounds pair adds no retained fields. `Signature::accepts` is also available in const evaluation; arbitrary public signatures retain their original descriptor semantics. Deferred overloads accept the exact union of signatures rather than an enclosing range.

The isolated optimized native/WASM consumers contain no descriptor iteration in the derived builtin check. A fixed two-argument `value` call reduces to `count == 2`. The dynamic consumer grows after inlining, so this does not establish a general binary-size reduction or a measured speedup. Luna's preceding actual-artifact audit found descriptor loops in the standalone helper, without proving that inspected evaluator bodies called that symbol directly.

The frozen change adds 23 shipping physical / 22 nonblank lines. Its 182 focused tests include all 1,093 cardinality arrangements of lengths zero through six, every builtin/overload and const evaluation, with strict Clippy and formatting. Root repeats the focused native gate after composition; the complete cross-host checkpoint follows separately. Public callback semantics, evaluation order and argument roles are unchanged.

[The proof](../evidence.md#const-arity-proof-tar-gz), 17,056,139 bytes, SHA-256 `7234ee0dabf875b8fbdce4be1c11e3396fa2a1f2acb41b100831e30cb40f9228`, verifies all 52 capsule entries. It retains source pins, before/after consumers and optimized output. A stale cached-codegen attempt and unsuccessful machine-size routes are explicitly excluded.
