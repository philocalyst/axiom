# Borrowed code glob lists

A code declaration can contain several globs with common inline or nested scopes. The parser now finds the lexical `on` separator and retains the complete pattern-list span. `CodeRule::patterns(book)` returns the standard library's borrowed `SplitWhitespace` iterator. It replaces the copied String and avoids copying scopes or recognizer programs per alternative.

Rename compares those authored words while preserving typed scope bindings. The code words remain literals even when they share an entity's spelling. Tests cover several globs, tab-separated inline scopes, nested scopes, source-pointer identity and missing patterns. Existing import, rename and real LSP protocol suites pass, as do all 722 workspace/all-target tests and strict Clippy/formatting. No allocation timing or whole-program speedup is claimed.

The unchanged 17-project audit now has eight clean checks, including all seven reference-clean projects. The extra clean project is the household example's independently solved ATM amount. Check counts do not establish financial-output parity.
