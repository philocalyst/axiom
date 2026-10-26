
/workspace/axiom-scheduler-root-integration/release-artifacts/axiom:     file format elf64-x86-64


Disassembly of section .text:

000000000079ba20 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next>:
  79ba20:	55                   	push   %rbp
  79ba21:	41 57                	push   %r15
  79ba23:	41 56                	push   %r14
  79ba25:	41 55                	push   %r13
  79ba27:	41 54                	push   %r12
  79ba29:	53                   	push   %rbx
  79ba2a:	48 83 ec 58          	sub    $0x58,%rsp
  79ba2e:	8b 4f 04             	mov    0x4(%rdi),%ecx
  79ba31:	44 8b 77 24          	mov    0x24(%rdi),%r14d
  79ba35:	44 39 f1             	cmp    %r14d,%ecx
  79ba38:	0f 9e c0             	setle  %al
  79ba3b:	22 07                	and    (%rdi),%al
  79ba3d:	31 ed                	xor    %ebp,%ebp
  79ba3f:	3c 01                	cmp    $0x1,%al
  79ba41:	0f 85 7c 01 00 00    	jne    79bbc3 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1a3>
  79ba47:	48 89 fb             	mov    %rdi,%rbx
  79ba4a:	89 4c 24 04          	mov    %ecx,0x4(%rsp)
  79ba4e:	48 8b 47 18          	mov    0x18(%rdi),%rax
  79ba52:	48 85 c0             	test   %rax,%rax
  79ba55:	74 7e                	je     79bad5 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0xb5>
  79ba57:	4c 8b 7b 10          	mov    0x10(%rbx),%r15
  79ba5b:	4c 8d 24 40          	lea    (%rax,%rax,2),%r12
  79ba5f:	4b 8d 04 27          	lea    (%r15,%r12,1),%rax
  79ba63:	48 8d 4b 08          	lea    0x8(%rbx),%rcx
  79ba67:	48 8d 53 20          	lea    0x20(%rbx),%rdx
  79ba6b:	4c 89 7c 24 08       	mov    %r15,0x8(%rsp)
  79ba70:	48 89 44 24 10       	mov    %rax,0x10(%rsp)
  79ba75:	4c 8d 74 24 18       	lea    0x18(%rsp),%r14
  79ba7a:	48 89 4c 24 18       	mov    %rcx,0x18(%rsp)
  79ba7f:	48 89 54 24 20       	mov    %rdx,0x20(%rsp)
  79ba84:	48 8d 44 24 04       	lea    0x4(%rsp),%rax
  79ba89:	48 89 44 24 28       	mov    %rax,0x28(%rsp)
  79ba8e:	49 83 c7 03          	add    $0x3,%r15
  79ba92:	66 66 66 66 66 2e 0f 	data16 data16 data16 data16 cs nopw 0x0(%rax,%rax,1)
  79ba99:	1f 84 00 00 00 00 00 
  79baa0:	41 0f b7 47 fd       	movzwl -0x3(%r15),%eax
  79baa5:	41 0f b6 77 ff       	movzbl -0x1(%r15),%esi
  79baaa:	c1 e6 10             	shl    $0x10,%esi
  79baad:	09 c6                	or     %eax,%esi
  79baaf:	4c 89 f7             	mov    %r14,%rdi
  79bab2:	e8 c9 4f d7 ff       	call   510a80 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}>
  79bab7:	a8 01                	test   $0x1,%al
  79bab9:	75 66                	jne    79bb21 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x101>
  79babb:	49 83 c7 03          	add    $0x3,%r15
  79babf:	49 83 c4 fd          	add    $0xfffffffffffffffd,%r12
  79bac3:	75 db                	jne    79baa0 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x80>
  79bac5:	31 c0                	xor    %eax,%eax
  79bac7:	44 8b 73 24          	mov    0x24(%rbx),%r14d
  79bacb:	83 f8 01             	cmp    $0x1,%eax
  79bace:	74 1c                	je     79baec <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0xcc>
  79bad0:	e9 ee 00 00 00       	jmp    79bbc3 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1a3>
  79bad5:	8b 7b 08             	mov    0x8(%rbx),%edi
  79bad8:	8b 73 0c             	mov    0xc(%rbx),%esi
  79badb:	8b 53 20             	mov    0x20(%rbx),%edx
  79bade:	e8 7d 69 eb ff       	call   652460 <<axiom_kernel::model::Cadence>::seek>
  79bae3:	83 f8 01             	cmp    $0x1,%eax
  79bae6:	0f 85 d7 00 00 00    	jne    79bbc3 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1a3>
  79baec:	44 39 f2             	cmp    %r14d,%edx
  79baef:	0f 8f ce 00 00 00    	jg     79bbc3 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1a3>
  79baf5:	89 d0                	mov    %edx,%eax
  79baf7:	ff c0                	inc    %eax
  79baf9:	8d 88 3a f9 0a 00    	lea    0xaf93a(%rax),%ecx
  79baff:	40 0f 91 c6          	setno  %sil
  79bb03:	81 f9 db b9 37 00    	cmp    $0x37b9db,%ecx
  79bb09:	0f 92 c1             	setb   %cl
  79bb0c:	40 20 f1             	and    %sil,%cl
  79bb0f:	0f b6 c9             	movzbl %cl,%ecx
  79bb12:	89 0b                	mov    %ecx,(%rbx)
  79bb14:	89 43 04             	mov    %eax,0x4(%rbx)
  79bb17:	bd 01 00 00 00       	mov    $0x1,%ebp
  79bb1c:	e9 a2 00 00 00       	jmp    79bbc3 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1a3>
  79bb21:	4c 89 7c 24 08       	mov    %r15,0x8(%rsp)
  79bb26:	48 8b 44 24 08       	mov    0x8(%rsp),%rax
  79bb2b:	48 89 44 24 30       	mov    %rax,0x30(%rsp)
  79bb30:	48 8b 44 24 10       	mov    0x10(%rsp),%rax
  79bb35:	48 89 44 24 38       	mov    %rax,0x38(%rsp)
  79bb3a:	48 8b 44 24 28       	mov    0x28(%rsp),%rax
  79bb3f:	48 89 44 24 50       	mov    %rax,0x50(%rsp)
  79bb44:	0f 10 44 24 18       	movups 0x18(%rsp),%xmm0
  79bb49:	0f 29 44 24 40       	movaps %xmm0,0x40(%rsp)
  79bb4e:	4c 8b 64 24 30       	mov    0x30(%rsp),%r12
  79bb53:	48 8b 44 24 38       	mov    0x38(%rsp),%rax
  79bb58:	49 39 c4             	cmp    %rax,%r12
  79bb5b:	74 54                	je     79bbb1 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x191>
  79bb5d:	4c 8d 74 24 40       	lea    0x40(%rsp),%r14
  79bb62:	4c 29 e0             	sub    %r12,%rax
  79bb65:	48 be ab aa aa aa aa 	movabs $0xaaaaaaaaaaaaaaab,%rsi
  79bb6c:	aa aa aa 
  79bb6f:	89 d1                	mov    %edx,%ecx
  79bb71:	48 f7 e6             	mul    %rsi
  79bb74:	49 89 d7             	mov    %rdx,%r15
  79bb77:	89 ca                	mov    %ecx,%edx
  79bb79:	49 d1 ef             	shr    $1,%r15
  79bb7c:	0f 1f 40 00          	nopl   0x0(%rax)
  79bb80:	41 89 d5             	mov    %edx,%r13d
  79bb83:	41 0f b7 04 24       	movzwl (%r12),%eax
  79bb88:	41 0f b6 74 24 02    	movzbl 0x2(%r12),%esi
  79bb8e:	c1 e6 10             	shl    $0x10,%esi
  79bb91:	09 c6                	or     %eax,%esi
  79bb93:	4c 89 f7             	mov    %r14,%rdi
  79bb96:	e8 e5 4e d7 ff       	call   510a80 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}>
  79bb9b:	41 39 d5             	cmp    %edx,%r13d
  79bb9e:	41 0f 4c d5          	cmovl  %r13d,%edx
  79bba2:	a8 01                	test   $0x1,%al
  79bba4:	41 0f 44 d5          	cmove  %r13d,%edx
  79bba8:	49 83 c4 03          	add    $0x3,%r12
  79bbac:	49 ff cf             	dec    %r15
  79bbaf:	75 cf                	jne    79bb80 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x160>
  79bbb1:	b8 01 00 00 00       	mov    $0x1,%eax
  79bbb6:	44 8b 73 24          	mov    0x24(%rbx),%r14d
  79bbba:	83 f8 01             	cmp    $0x1,%eax
  79bbbd:	0f 84 29 ff ff ff    	je     79baec <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0xcc>
  79bbc3:	89 e8                	mov    %ebp,%eax
  79bbc5:	48 83 c4 58          	add    $0x58,%rsp
  79bbc9:	5b                   	pop    %rbx
  79bbca:	41 5c                	pop    %r12
  79bbcc:	41 5d                	pop    %r13
  79bbce:	41 5e                	pop    %r14
  79bbd0:	41 5f                	pop    %r15
  79bbd2:	5d                   	pop    %rbp
  79bbd3:	c3                   	ret

Disassembly of section .init:

Disassembly of section .fini:

Disassembly of section .plt:
