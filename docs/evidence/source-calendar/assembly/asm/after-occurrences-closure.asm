
/workspace/axiom-scheduler-root-integration/release-artifacts/axiom:     file format elf64-x86-64


Disassembly of section .text:

0000000000510a80 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}>:
  510a80:	55                   	push   %rbp
  510a81:	41 57                	push   %r15
  510a83:	41 56                	push   %r14
  510a85:	41 55                	push   %r13
  510a87:	41 54                	push   %r12
  510a89:	53                   	push   %rbx
  510a8a:	50                   	push   %rax
  510a8b:	89 f5                	mov    %esi,%ebp
  510a8d:	48 8b 07             	mov    (%rdi),%rax
  510a90:	48 8b 4f 08          	mov    0x8(%rdi),%rcx
  510a94:	44 8b 38             	mov    (%rax),%r15d
  510a97:	44 8b 60 04          	mov    0x4(%rax),%r12d
  510a9b:	44 8b 29             	mov    (%rcx),%r13d
  510a9e:	48 8b 47 10          	mov    0x10(%rdi),%rax
  510aa2:	44 8b 30             	mov    (%rax),%r14d
  510aa5:	89 f7                	mov    %esi,%edi
  510aa7:	44 89 f6             	mov    %r14d,%esi
  510aaa:	e8 a1 46 14 00       	call   655150 <<axiom_kernel::model::Landing>::land>
  510aaf:	31 db                	xor    %ebx,%ebx
  510ab1:	83 f8 01             	cmp    $0x1,%eax
  510ab4:	0f 85 94 00 00 00    	jne    510b4e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0xce>
  510aba:	44 89 7c 24 04       	mov    %r15d,0x4(%rsp)
  510abf:	44 0f b6 fd          	movzbl %bpl,%r15d
  510ac3:	44 39 f2             	cmp    %r14d,%edx
  510ac6:	7d 6f                	jge    510b37 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0xb7>
  510ac8:	40 84 ed             	test   %bpl,%bpl
  510acb:	74 0f                	je     510adc <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0x5c>
  510acd:	41 83 ff 01          	cmp    $0x1,%r15d
  510ad1:	75 45                	jne    510b18 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0x98>
  510ad3:	89 d7                	mov    %edx,%edi
  510ad5:	e8 66 b4 05 00       	call   56bf40 <<axiom_kernel::scalar::DayRange>::year>
  510ada:	eb 3c                	jmp    510b18 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0x98>
  510adc:	89 d7                	mov    %edx,%edi
  510ade:	ff 15 84 37 58 00    	call   *0x583784(%rip)        # a94268 <_DYNAMIC+0x17a8>
  510ae4:	89 c7                	mov    %eax,%edi
  510ae6:	be 01 00 00 00       	mov    $0x1,%esi
  510aeb:	ff 15 d7 32 58 00    	call   *0x5832d7(%rip)        # a93dc8 <_DYNAMIC+0x1308>
  510af1:	89 d1                	mov    %edx,%ecx
  510af3:	ba a0 c0 2c 00       	mov    $0x2cc0a0,%edx
  510af8:	83 f8 01             	cmp    $0x1,%eax
  510afb:	75 1b                	jne    510b18 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0x98>
  510afd:	8d 51 ff             	lea    -0x1(%rcx),%edx
  510b00:	8d 82 5f 3f d3 ff    	lea    -0x2cc0a1(%rdx),%eax
  510b06:	3d 25 46 c8 ff       	cmp    $0xffc84625,%eax
  510b0b:	b8 a0 c0 2c 00       	mov    $0x2cc0a0,%eax
  510b10:	0f 42 d0             	cmovb  %eax,%edx
  510b13:	ff c9                	dec    %ecx
  510b15:	0f 40 d0             	cmovo  %eax,%edx
  510b18:	ff c2                	inc    %edx
  510b1a:	70 32                	jo     510b4e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0xce>
  510b1c:	8d 82 3a f9 0a 00    	lea    0xaf93a(%rdx),%eax
  510b22:	3d da b9 37 00       	cmp    $0x37b9da,%eax
  510b27:	77 25                	ja     510b4e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0xce>
  510b29:	89 ef                	mov    %ebp,%edi
  510b2b:	89 d6                	mov    %edx,%esi
  510b2d:	e8 1e 46 14 00       	call   655150 <<axiom_kernel::model::Landing>::land>
  510b32:	83 f8 01             	cmp    $0x1,%eax
  510b35:	75 17                	jne    510b4e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0xce>
  510b37:	40 84 ed             	test   %bpl,%bpl
  510b3a:	74 23                	je     510b5f <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0xdf>
  510b3c:	41 83 ff 01          	cmp    $0x1,%r15d
  510b40:	75 37                	jne    510b79 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0xf9>
  510b42:	89 d7                	mov    %edx,%edi
  510b44:	e8 f7 b3 05 00       	call   56bf40 <<axiom_kernel::scalar::DayRange>::year>
  510b49:	41 89 c7             	mov    %eax,%r15d
  510b4c:	eb 4b                	jmp    510b99 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0x119>
  510b4e:	89 d8                	mov    %ebx,%eax
  510b50:	48 83 c4 08          	add    $0x8,%rsp
  510b54:	5b                   	pop    %rbx
  510b55:	41 5c                	pop    %r12
  510b57:	41 5d                	pop    %r13
  510b59:	41 5e                	pop    %r14
  510b5b:	41 5f                	pop    %r15
  510b5d:	5d                   	pop    %rbp
  510b5e:	c3                   	ret
  510b5f:	89 d7                	mov    %edx,%edi
  510b61:	ff 15 01 37 58 00    	call   *0x583701(%rip)        # a94268 <_DYNAMIC+0x17a8>
  510b67:	41 89 c7             	mov    %eax,%r15d
  510b6a:	89 c7                	mov    %eax,%edi
  510b6c:	be 01 00 00 00       	mov    $0x1,%esi
  510b71:	ff 15 51 32 58 00    	call   *0x583251(%rip)        # a93dc8 <_DYNAMIC+0x1308>
  510b77:	eb 20                	jmp    510b99 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0x119>
  510b79:	44 8d 7a fa          	lea    -0x6(%rdx),%r15d
  510b7d:	41 8d 87 5f 3f d3 ff 	lea    -0x2cc0a1(%r15),%eax
  510b84:	3d 25 46 c8 ff       	cmp    $0xffc84625,%eax
  510b89:	b8 c6 06 f5 ff       	mov    $0xfff506c6,%eax
  510b8e:	44 0f 42 f8          	cmovb  %eax,%r15d
  510b92:	83 c2 fa             	add    $0xfffffffa,%edx
  510b95:	44 0f 40 f8          	cmovo  %eax,%r15d
  510b99:	8b 7c 24 04          	mov    0x4(%rsp),%edi
  510b9d:	44 89 e6             	mov    %r12d,%esi
  510ba0:	44 89 ea             	mov    %r13d,%edx
  510ba3:	44 89 f9             	mov    %r15d,%ecx
  510ba6:	e8 b5 18 14 00       	call   652460 <<axiom_kernel::model::Cadence>::seek>
  510bab:	89 d6                	mov    %edx,%esi
  510bad:	a8 01                	test   $0x1,%al
  510baf:	74 9d                	je     510b4e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0xce>
  510bb1:	89 ef                	mov    %ebp,%edi
  510bb3:	e8 98 45 14 00       	call   655150 <<axiom_kernel::model::Landing>::land>
  510bb8:	44 39 f2             	cmp    %r14d,%edx
  510bbb:	0f 9d c1             	setge  %cl
  510bbe:	20 c1                	and    %al,%cl
  510bc0:	0f b6 d9             	movzbl %cl,%ebx
  510bc3:	eb 89                	jmp    510b4e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}+0xce>

Disassembly of section .init:

Disassembly of section .fini:

Disassembly of section .plt:
