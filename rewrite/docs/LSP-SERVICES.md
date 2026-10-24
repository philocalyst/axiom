# Editor language services

The server uses the same immutable request snapshots, cached lossless Document and canonical semantic references as the kernel. It supports stdio and caller-owned lsp-server memory transports. Positions and result ranges use UTF-16 through Ropey, including CRLF and non-BMP characters.

Implemented builtins expose one `expr::Builtin` catalog: names, signatures, parameter labels and plaintext documentation feed both evaluator dispatch and editor services. Signature help handles nested calls, strings containing delimiters, incomplete calls, grouped operands and variadic min/max. It offers only implemented builtins; unknown functions and parameter indexing do not acquire invented signatures. Hover on a builtin call and completion reuse the same documentation. These methods do not evaluate expressions or reparse source.

Document highlights use cursor-visible canonical symbol references in the current file. Declarations are Write highlights and uses are Read highlights. Strings, literals, late-bound and unresolved references are excluded. Local bindings currently have no canonical binding-origin ID, so local highlights return an empty result rather than grouping unrelated shadows by spelling.

A full fact/code label can identify several authored motions. Definition navigation returns all distinct matching event locations, using the same `Book::code_events` membership as Why. References and highlights use the exact canonical label spans; no prefix search or unique declaration is invented. Matches remain within the routed book in a multi-root workspace.

Selection ranges expand from semantic leaf/token through matched delimiters, the line, indentation subtrees and the document. Parents strictly contain children. This is structural selection from the cached syntax index, not a second expression parser. Existing folding remains based on multiline indentation subtrees; comment folding and a complete expression-operand tree are not added.

Read-only shipped-system documents support these inspection requests. No command or edit is added. Pending responses retain their dispatched source versions, cancellation uses the existing request queue, and stale diagnostics remain suppressed. Selection/highlight/signature responses have no LSP version field; their ranges refer to the captured inputs.

The supplied Claude reference at fed4762 has no LSP server: its remaining-work document leaves LSP as an unassigned roadmap. These services extend the rewrite beyond that branch. They do not establish a complete LSP implementation: local highlights, user-parameter signatures, richer structural selection and other standard services remain outside this focused change. Existing CodeLens balance labels still carry the baseline's empty command and are not counted as working navigation.
