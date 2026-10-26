
/workspace/axiom-period-header-root-integration/release-artifacts/axiom:     file format elf64-x86-64


Disassembly of section .text:

000000000079ae80 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next>:
  79ae80:	55                   	push   %rbp
  79ae81:	41 57                	push   %r15
  79ae83:	41 56                	push   %r14
  79ae85:	41 55                	push   %r13
  79ae87:	41 54                	push   %r12
  79ae89:	53                   	push   %rbx
  79ae8a:	48 83 ec 58          	sub    $0x58,%rsp
  79ae8e:	8b 4f 34             	mov    0x34(%rdi),%ecx
  79ae91:	8b 5f 38             	mov    0x38(%rdi),%ebx
  79ae94:	31 c0                	xor    %eax,%eax
  79ae96:	89 4c 24 2c          	mov    %ecx,0x2c(%rsp)
  79ae9a:	39 d9                	cmp    %ebx,%ecx
  79ae9c:	7e 0f                	jle    79aead <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x2d>
  79ae9e:	48 83 c4 58          	add    $0x58,%rsp
  79aea2:	5b                   	pop    %rbx
  79aea3:	41 5c                	pop    %r12
  79aea5:	41 5d                	pop    %r13
  79aea7:	41 5e                	pop    %r14
  79aea9:	41 5f                	pop    %r15
  79aeab:	5d                   	pop    %rbp
  79aeac:	c3                   	ret
  79aead:	8b 4f 10             	mov    0x10(%rdi),%ecx
  79aeb0:	83 f9 01             	cmp    $0x1,%ecx
  79aeb3:	48 89 7c 24 30       	mov    %rdi,0x30(%rsp)
  79aeb8:	74 4d                	je     79af07 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x87>
  79aeba:	c7 44 24 0c 01 00 00 	movl   $0x1,0xc(%rsp)
  79aec1:	00 
  79aec2:	85 c9                	test   %ecx,%ecx
  79aec4:	75 4e                	jne    79af14 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x94>
  79aec6:	8b 57 04             	mov    0x4(%rdi),%edx
  79aec9:	39 da                	cmp    %ebx,%edx
  79aecb:	0f 9e c1             	setle  %cl
  79aece:	22 0f                	and    (%rdi),%cl
  79aed0:	80 f9 01             	cmp    $0x1,%cl
  79aed3:	75 c9                	jne    79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79aed5:	48 8b 7c 24 30       	mov    0x30(%rsp),%rdi
  79aeda:	8b 47 14             	mov    0x14(%rdi),%eax
  79aedd:	31 c9                	xor    %ecx,%ecx
  79aedf:	85 c0                	test   %eax,%eax
  79aee1:	0f 88 a5 07 00 00    	js     79b68c <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x80c>
  79aee7:	01 d0                	add    %edx,%eax
  79aee9:	0f 80 9d 07 00 00    	jo     79b68c <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x80c>
  79aeef:	89 c6                	mov    %eax,%esi
  79aef1:	81 c6 3a f9 0a 00    	add    $0xaf93a,%esi
  79aef7:	31 c9                	xor    %ecx,%ecx
  79aef9:	81 fe db b9 37 00    	cmp    $0x37b9db,%esi
  79aeff:	0f 92 c1             	setb   %cl
  79af02:	e9 85 07 00 00       	jmp    79b68c <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x80c>
  79af07:	8b 4f 14             	mov    0x14(%rdi),%ecx
  79af0a:	83 f9 01             	cmp    $0x1,%ecx
  79af0d:	83 d1 00             	adc    $0x0,%ecx
  79af10:	89 4c 24 0c          	mov    %ecx,0xc(%rsp)
  79af14:	4c 8b 67 20          	mov    0x20(%rdi),%r12
  79af18:	4d 85 e4             	test   %r12,%r12
  79af1b:	74 81                	je     79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79af1d:	41 b9 98 83 6d b3    	mov    $0xb36d8398,%r9d
  79af23:	4c 8b 77 18          	mov    0x18(%rdi),%r14
  79af27:	4b 8d 2c 64          	lea    (%r12,%r12,2),%rbp
  79af2b:	8b 47 30             	mov    0x30(%rdi),%eax
  79af2e:	89 44 24 20          	mov    %eax,0x20(%rsp)
  79af32:	89 c1                	mov    %eax,%ecx
  79af34:	81 c1 8c 3d 25 00    	add    $0x253d8c,%ecx
  79af3a:	0f 90 c0             	seto   %al
  79af3d:	8d 91 d3 01 ae ff    	lea    -0x51fe2d(%rcx),%edx
  79af43:	81 fa dc 8a 90 ff    	cmp    $0xff908adc,%edx
  79af49:	41 0f 92 c2          	setb   %r10b
  79af4d:	8d 91 49 a0 b3 33    	lea    0x33b3a049(%rcx),%edx
  79af53:	49 8d b1 5b 97 3e 32 	lea    0x323e975b(%r9),%rsi
  79af5a:	48 89 74 24 18       	mov    %rsi,0x18(%rsp)
  79af5f:	48 0f af d6          	imul   %rsi,%rdx
  79af63:	48 89 d6             	mov    %rdx,%rsi
  79af66:	48 c1 ee 0f          	shr    $0xf,%rsi
  79af6a:	48 c1 ea 2f          	shr    $0x2f,%rdx
  79af6e:	81 fe 54 e9 8e 02    	cmp    $0x28ee954,%esi
  79af74:	40 0f 93 c6          	setae  %sil
  79af78:	f6 c2 03             	test   $0x3,%dl
  79af7b:	41 0f 94 c0          	sete   %r8b
  79af7f:	41 08 f0             	or     %sil,%r8b
  79af82:	01 d1                	add    %edx,%ecx
  79af84:	81 c1 49 a0 b3 33    	add    $0x33b3a049,%ecx
  79af8a:	c1 ea 02             	shr    $0x2,%edx
  79af8d:	29 d1                	sub    %edx,%ecx
  79af8f:	49 0f af c9          	imul   %r9,%rcx
  79af93:	48 89 ca             	mov    %rcx,%rdx
  79af96:	48 c1 ea 08          	shr    $0x8,%rdx
  79af9a:	48 c1 e9 28          	shr    $0x28,%rcx
  79af9e:	89 d2                	mov    %edx,%edx
  79afa0:	48 69 d2 b5 05 00 00 	imul   $0x5b5,%rdx,%rdx
  79afa7:	48 c1 ea 22          	shr    $0x22,%rdx
  79afab:	41 0f b6 f0          	movzbl %r8b,%esi
  79afaf:	01 d6                	add    %edx,%esi
  79afb1:	c1 e1 0a             	shl    $0xa,%ecx
  79afb4:	01 f1                	add    %esi,%ecx
  79afb6:	81 c1 00 c0 c2 6e    	add    $0x6ec2c000,%ecx
  79afbc:	c1 f9 0a             	sar    $0xa,%ecx
  79afbf:	48 89 4c 24 38       	mov    %rcx,0x38(%rsp)
  79afc4:	ff c9                	dec    %ecx
  79afc6:	89 4c 24 24          	mov    %ecx,0x24(%rsp)
  79afca:	0f b6 4f 08          	movzbl 0x8(%rdi),%ecx
  79afce:	88 4c 24 0a          	mov    %cl,0xa(%rsp)
  79afd2:	8b 4f 0c             	mov    0xc(%rdi),%ecx
  79afd5:	89 4c 24 28          	mov    %ecx,0x28(%rsp)
  79afd9:	44 8b 6f 3c          	mov    0x3c(%rdi),%r13d
  79afdd:	4c 8b 7f 28          	mov    0x28(%rdi),%r15
  79afe1:	41 08 c2             	or     %al,%r10b
  79afe4:	44 88 54 24 0b       	mov    %r10b,0xb(%rsp)
  79afe9:	48 89 6c 24 48       	mov    %rbp,0x48(%rsp)
  79afee:	4c 89 64 24 40       	mov    %r12,0x40(%rsp)
  79aff3:	89 5c 24 10          	mov    %ebx,0x10(%rsp)
  79aff7:	66 0f 1f 84 00 00 00 	nopw   0x0(%rax,%rax,1)
  79affe:	00 00 
  79b000:	31 c0                	xor    %eax,%eax
  79b002:	66 66 66 66 66 2e 0f 	data16 data16 data16 data16 cs nopw 0x0(%rax,%rax,1)
  79b009:	1f 84 00 00 00 00 00 
  79b010:	41 80 3c 06 01       	cmpb   $0x1,(%r14,%rax,1)
  79b015:	74 19                	je     79b030 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1b0>
  79b017:	48 83 c0 03          	add    $0x3,%rax
  79b01b:	48 39 c5             	cmp    %rax,%rbp
  79b01e:	75 f0                	jne    79b010 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x190>
  79b020:	8b 7c 24 20          	mov    0x20(%rsp),%edi
  79b024:	ff 15 1e 94 2f 00    	call   *0x2f941e(%rip)        # a94448 <_DYNAMIC+0x17a8>
  79b02a:	89 c7                	mov    %eax,%edi
  79b02c:	eb 4b                	jmp    79b079 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1f9>
  79b02e:	66 90                	xchg   %ax,%ax
  79b030:	80 7c 24 0b 00       	cmpb   $0x0,0xb(%rsp)
  79b035:	0f 85 bd 05 00 00    	jne    79b5f8 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x778>
  79b03b:	48 8b 44 24 38       	mov    0x38(%rsp),%rax
  79b040:	81 7c 24 24 0f 27 00 	cmpl   $0x270f,0x24(%rsp)
  79b047:	00 
  79b048:	0f 83 2b 06 00 00    	jae    79b679 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x7f9>
  79b04e:	05 3f 42 0f 00       	add    $0xf423f,%eax
  79b053:	48 69 c8 1f 85 eb 51 	imul   $0x51eb851f,%rax,%rcx
  79b05a:	48 89 ca             	mov    %rcx,%rdx
  79b05d:	48 c1 ea 25          	shr    $0x25,%rdx
  79b061:	69 c0 b5 05 00 00    	imul   $0x5b5,%eax,%eax
  79b067:	c1 e8 02             	shr    $0x2,%eax
  79b06a:	48 c1 e9 27          	shr    $0x27,%rcx
  79b06e:	29 d1                	sub    %edx,%ecx
  79b070:	8d 3c 01             	lea    (%rcx,%rax,1),%edi
  79b073:	81 c7 42 de 2f ea    	add    $0xea2fde42,%edi
  79b079:	44 89 6c 24 14       	mov    %r13d,0x14(%rsp)
  79b07e:	44 89 ee             	mov    %r13d,%esi
  79b081:	ff 15 21 8f 2f 00    	call   *0x2f8f21(%rip)        # a93fa8 <_DYNAMIC+0x1308>
  79b087:	89 c1                	mov    %eax,%ecx
  79b089:	31 c0                	xor    %eax,%eax
  79b08b:	83 f9 01             	cmp    $0x1,%ecx
  79b08e:	0f 85 0a fe ff ff    	jne    79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b094:	41 89 d5             	mov    %edx,%r13d
  79b097:	39 da                	cmp    %ebx,%edx
  79b099:	0f 8f ff fd ff ff    	jg     79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b09f:	4d 39 e7             	cmp    %r12,%r15
  79b0a2:	0f 83 f3 05 00 00    	jae    79b69b <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x81b>
  79b0a8:	4b 8d 14 7f          	lea    (%r15,%r15,2),%rdx
  79b0ac:	49 8d 0c 16          	lea    (%r14,%rdx,1),%rcx
  79b0b0:	41 0f b6 14 16       	movzbl (%r14,%rdx,1),%edx
  79b0b5:	85 d2                	test   %edx,%edx
  79b0b7:	74 47                	je     79b100 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x280>
  79b0b9:	83 fa 01             	cmp    $0x1,%edx
  79b0bc:	0f 85 dc fd ff ff    	jne    79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b0c2:	0f b6 79 01          	movzbl 0x1(%rcx),%edi
  79b0c6:	44 0f b6 41 02       	movzbl 0x2(%rcx),%r8d
  79b0cb:	41 81 c5 8c 3d 25 00 	add    $0x253d8c,%r13d
  79b0d2:	0f 81 fc 00 00 00    	jno    79b1d4 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x354>
  79b0d8:	b9 b2 07 00 00       	mov    $0x7b2,%ecx
  79b0dd:	41 b1 01             	mov    $0x1,%r9b
  79b0e0:	8d 57 ff             	lea    -0x1(%rdi),%edx
  79b0e3:	80 fa 0b             	cmp    $0xb,%dl
  79b0e6:	0f 86 7a 01 00 00    	jbe    79b266 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x3e6>
  79b0ec:	e9 ad fd ff ff       	jmp    79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b0f1:	66 66 66 66 66 66 2e 	data16 data16 data16 data16 data16 cs nopw 0x0(%rax,%rax,1)
  79b0f8:	0f 1f 84 00 00 00 00 
  79b0ff:	00 
  79b100:	44 0f b6 41 01       	movzbl 0x1(%rcx),%r8d
  79b105:	41 81 c5 8c 3d 25 00 	add    $0x253d8c,%r13d
  79b10c:	0f 80 4b 05 00 00    	jo     79b65d <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x7dd>
  79b112:	41 8d 8d d3 01 ae ff 	lea    -0x51fe2d(%r13),%ecx
  79b119:	81 f9 dc 8a 90 ff    	cmp    $0xff908adc,%ecx
  79b11f:	0f 82 dd 04 00 00    	jb     79b602 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x782>
  79b125:	41 8d 95 49 a0 b3 33 	lea    0x33b3a049(%r13),%edx
  79b12c:	48 0f af 54 24 18    	imul   0x18(%rsp),%rdx
  79b132:	48 89 d1             	mov    %rdx,%rcx
  79b135:	48 c1 e9 0f          	shr    $0xf,%rcx
  79b139:	48 c1 ea 2f          	shr    $0x2f,%rdx
  79b13d:	81 f9 54 e9 8e 02    	cmp    $0x28ee954,%ecx
  79b143:	0f 93 c1             	setae  %cl
  79b146:	f6 c2 03             	test   $0x3,%dl
  79b149:	40 0f 94 c6          	sete   %sil
  79b14d:	40 08 ce             	or     %cl,%sil
  79b150:	42 8d 0c 2a          	lea    (%rdx,%r13,1),%ecx
  79b154:	81 c1 49 a0 b3 33    	add    $0x33b3a049,%ecx
  79b15a:	c1 ea 02             	shr    $0x2,%edx
  79b15d:	29 d1                	sub    %edx,%ecx
  79b15f:	ba 98 83 6d b3       	mov    $0xb36d8398,%edx
  79b164:	48 0f af ca          	imul   %rdx,%rcx
  79b168:	48 89 ca             	mov    %rcx,%rdx
  79b16b:	48 c1 ea 08          	shr    $0x8,%rdx
  79b16f:	48 c1 e9 28          	shr    $0x28,%rcx
  79b173:	89 d2                	mov    %edx,%edx
  79b175:	48 69 d2 b5 05 00 00 	imul   $0x5b5,%rdx,%rdx
  79b17c:	48 c1 ea 22          	shr    $0x22,%rdx
  79b180:	40 0f b6 f6          	movzbl %sil,%esi
  79b184:	01 f2                	add    %esi,%edx
  79b186:	f6 c1 03             	test   $0x3,%cl
  79b189:	40 0f 94 c7          	sete   %dil
  79b18d:	40 20 fe             	and    %dil,%sil
  79b190:	c1 e1 0a             	shl    $0xa,%ecx
  79b193:	40 0f b6 f6          	movzbl %sil,%esi
  79b197:	c1 e6 09             	shl    $0x9,%esi
  79b19a:	01 f1                	add    %esi,%ecx
  79b19c:	81 c1 00 c0 c2 6e    	add    $0x6ec2c000,%ecx
  79b1a2:	09 d1                	or     %edx,%ecx
  79b1a4:	0f ba e1 09          	bt     $0x9,%ecx
  79b1a8:	b9 00 00 00 00       	mov    $0x0,%ecx
  79b1ad:	83 d1 3b             	adc    $0x3b,%ecx
  79b1b0:	31 f6                	xor    %esi,%esi
  79b1b2:	39 ca                	cmp    %ecx,%edx
  79b1b4:	40 0f 97 c6          	seta   %sil
  79b1b8:	bf 00 00 00 00       	mov    $0x0,%edi
  79b1bd:	0f 46 cf             	cmovbe %edi,%ecx
  79b1c0:	29 ca                	sub    %ecx,%edx
  79b1c2:	69 ca 0c 01 00 00    	imul   $0x10c,%edx,%ecx
  79b1c8:	81 c1 5c 1f 00 00    	add    $0x1f5c,%ecx
  79b1ce:	c1 e9 0d             	shr    $0xd,%ecx
  79b1d1:	8d 3c 71             	lea    (%rcx,%rsi,2),%edi
  79b1d4:	41 8d 8d d3 01 ae ff 	lea    -0x51fe2d(%r13),%ecx
  79b1db:	81 f9 dc 8a 90 ff    	cmp    $0xff908adc,%ecx
  79b1e1:	0f 82 31 04 00 00    	jb     79b618 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x798>
  79b1e7:	41 8d 8d 49 a0 b3 33 	lea    0x33b3a049(%r13),%ecx
  79b1ee:	48 0f af 4c 24 18    	imul   0x18(%rsp),%rcx
  79b1f4:	48 89 ca             	mov    %rcx,%rdx
  79b1f7:	48 c1 ea 0f          	shr    $0xf,%rdx
  79b1fb:	48 c1 e9 2f          	shr    $0x2f,%rcx
  79b1ff:	81 fa 54 e9 8e 02    	cmp    $0x28ee954,%edx
  79b205:	0f 93 c2             	setae  %dl
  79b208:	f6 c1 03             	test   $0x3,%cl
  79b20b:	40 0f 94 c6          	sete   %sil
  79b20f:	40 08 d6             	or     %dl,%sil
  79b212:	42 8d 14 29          	lea    (%rcx,%r13,1),%edx
  79b216:	81 c2 49 a0 b3 33    	add    $0x33b3a049,%edx
  79b21c:	c1 e9 02             	shr    $0x2,%ecx
  79b21f:	29 ca                	sub    %ecx,%edx
  79b221:	b9 98 83 6d b3       	mov    $0xb36d8398,%ecx
  79b226:	48 0f af d1          	imul   %rcx,%rdx
  79b22a:	48 89 d1             	mov    %rdx,%rcx
  79b22d:	48 c1 e9 08          	shr    $0x8,%rcx
  79b231:	48 c1 ea 28          	shr    $0x28,%rdx
  79b235:	89 c9                	mov    %ecx,%ecx
  79b237:	48 69 c9 b5 05 00 00 	imul   $0x5b5,%rcx,%rcx
  79b23e:	48 c1 e9 22          	shr    $0x22,%rcx
  79b242:	40 0f b6 f6          	movzbl %sil,%esi
  79b246:	01 ce                	add    %ecx,%esi
  79b248:	c1 e2 0a             	shl    $0xa,%edx
  79b24b:	8d 0c 32             	lea    (%rdx,%rsi,1),%ecx
  79b24e:	81 c1 00 c0 c2 6e    	add    $0x6ec2c000,%ecx
  79b254:	c1 f9 0a             	sar    $0xa,%ecx
  79b257:	45 31 c9             	xor    %r9d,%r9d
  79b25a:	8d 57 ff             	lea    -0x1(%rdi),%edx
  79b25d:	80 fa 0b             	cmp    $0xb,%dl
  79b260:	0f 87 38 fc ff ff    	ja     79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b266:	8d 71 ff             	lea    -0x1(%rcx),%esi
  79b269:	81 fe 0e 27 00 00    	cmp    $0x270e,%esi
  79b26f:	0f 87 29 fc ff ff    	ja     79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b275:	44 89 cb             	mov    %r9d,%ebx
  79b278:	45 89 c4             	mov    %r8d,%r12d
  79b27b:	4c 89 fd             	mov    %r15,%rbp
  79b27e:	69 c1 d7 03 00 02    	imul   $0x20003d7,%ecx,%eax
  79b284:	25 0f 7c 00 06       	and    $0x6007c0f,%eax
  79b289:	3d 01 7c 00 00       	cmp    $0x7c01,%eax
  79b28e:	49 89 ff             	mov    %rdi,%r15
  79b291:	40 0f b6 f7          	movzbl %dil,%esi
  79b295:	48 8d 05 7c 1c 8c ff 	lea    -0x73e384(%rip),%rax        # 5cf18 <anon.2ee3456a854d82334a7fe8d0f75b9b72.897.llvm.7884694975234415344>
  79b29c:	48 8d 15 8d 1c 8c ff 	lea    -0x73e373(%rip),%rdx        # 5cf30 <anon.2ee3456a854d82334a7fe8d0f75b9b72.897.llvm.7884694975234415344+0x18>
  79b2a3:	48 0f 42 c2          	cmovb  %rdx,%rax
  79b2a7:	48 89 74 24 50       	mov    %rsi,0x50(%rsp)
  79b2ac:	0f b7 44 70 fe       	movzwl -0x2(%rax,%rsi,2),%eax
  79b2b1:	ff c0                	inc    %eax
  79b2b3:	c1 e1 0a             	shl    $0xa,%ecx
  79b2b6:	0f b7 d0             	movzwl %ax,%edx
  79b2b9:	09 ca                	or     %ecx,%edx
  79b2bb:	c1 ea 0a             	shr    $0xa,%edx
  79b2be:	25 ff 01 00 00       	and    $0x1ff,%eax
  79b2c3:	81 c2 3f 42 0f 00    	add    $0xf423f,%edx
  79b2c9:	48 69 ca 29 5c 8f 02 	imul   $0x28f5c29,%rdx,%rcx
  79b2d0:	48 c1 e9 20          	shr    $0x20,%rcx
  79b2d4:	69 f2 b5 05 00 00    	imul   $0x5b5,%edx,%esi
  79b2da:	c1 ee 02             	shr    $0x2,%esi
  79b2dd:	48 69 d2 0b d7 a3 00 	imul   $0xa3d70b,%rdx,%rdx
  79b2e4:	48 c1 ea 20          	shr    $0x20,%rdx
  79b2e8:	29 c8                	sub    %ecx,%eax
  79b2ea:	01 d0                	add    %edx,%eax
  79b2ec:	8d 3c 06             	lea    (%rsi,%rax,1),%edi
  79b2ef:	81 c7 41 de 2f ea    	add    $0xea2fde41,%edi
  79b2f5:	be 01 00 00 00       	mov    $0x1,%esi
  79b2fa:	ff 15 a8 8c 2f 00    	call   *0x2f8ca8(%rip)        # a93fa8 <_DYNAMIC+0x1308>
  79b300:	83 f8 01             	cmp    $0x1,%eax
  79b303:	75 3b                	jne    79b340 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x4c0>
  79b305:	ff ca                	dec    %edx
  79b307:	0f 90 c1             	seto   %cl
  79b30a:	8d 82 5f 3f d3 ff    	lea    -0x2cc0a1(%rdx),%eax
  79b310:	3d 25 46 c8 ff       	cmp    $0xffc84625,%eax
  79b315:	0f 92 c0             	setb   %al
  79b318:	08 c8                	or     %cl,%al
  79b31a:	81 c2 8c 3d 25 00    	add    $0x253d8c,%edx
  79b320:	0f 90 c1             	seto   %cl
  79b323:	84 c0                	test   %al,%al
  79b325:	be 2c fe 51 00       	mov    $0x51fe2c,%esi
  79b32a:	0f 45 d6             	cmovne %esi,%edx
  79b32d:	f6 d0                	not    %al
  79b32f:	20 c8                	and    %cl,%al
  79b331:	eb 14                	jmp    79b347 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x4c7>
  79b333:	66 66 66 66 2e 0f 1f 	data16 data16 data16 cs nopw 0x0(%rax,%rax,1)
  79b33a:	84 00 00 00 00 00 
  79b340:	ba 2c fe 51 00       	mov    $0x51fe2c,%edx
  79b345:	31 c0                	xor    %eax,%eax
  79b347:	b1 01                	mov    $0x1,%cl
  79b349:	a8 01                	test   $0x1,%al
  79b34b:	4d 89 f9             	mov    %r15,%r9
  79b34e:	0f 85 dd 02 00 00    	jne    79b631 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x7b1>
  79b354:	8d 82 d3 01 ae ff    	lea    -0x51fe2d(%rdx),%eax
  79b35a:	3d dc 8a 90 ff       	cmp    $0xff908adc,%eax
  79b35f:	49 89 ef             	mov    %rbp,%r15
  79b362:	0f 82 ae 00 00 00    	jb     79b416 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x596>
  79b368:	8d 8a 49 a0 b3 33    	lea    0x33b3a049(%rdx),%ecx
  79b36e:	48 0f af 4c 24 18    	imul   0x18(%rsp),%rcx
  79b374:	48 89 c8             	mov    %rcx,%rax
  79b377:	48 c1 e8 0f          	shr    $0xf,%rax
  79b37b:	48 c1 e9 2f          	shr    $0x2f,%rcx
  79b37f:	3d 54 e9 8e 02       	cmp    $0x28ee954,%eax
  79b384:	0f 93 c0             	setae  %al
  79b387:	f6 c1 03             	test   $0x3,%cl
  79b38a:	40 0f 94 c6          	sete   %sil
  79b38e:	40 08 c6             	or     %al,%sil
  79b391:	8d 04 0a             	lea    (%rdx,%rcx,1),%eax
  79b394:	05 49 a0 b3 33       	add    $0x33b3a049,%eax
  79b399:	c1 e9 02             	shr    $0x2,%ecx
  79b39c:	29 c8                	sub    %ecx,%eax
  79b39e:	b9 98 83 6d b3       	mov    $0xb36d8398,%ecx
  79b3a3:	48 0f af c1          	imul   %rcx,%rax
  79b3a7:	48 89 c1             	mov    %rax,%rcx
  79b3aa:	48 c1 e9 08          	shr    $0x8,%rcx
  79b3ae:	48 c1 e8 28          	shr    $0x28,%rax
  79b3b2:	89 c9                	mov    %ecx,%ecx
  79b3b4:	48 69 c9 b5 05 00 00 	imul   $0x5b5,%rcx,%rcx
  79b3bb:	48 c1 e9 22          	shr    $0x22,%rcx
  79b3bf:	40 0f b6 d6          	movzbl %sil,%edx
  79b3c3:	01 d1                	add    %edx,%ecx
  79b3c5:	a8 03                	test   $0x3,%al
  79b3c7:	40 0f 94 c6          	sete   %sil
  79b3cb:	40 20 f2             	and    %sil,%dl
  79b3ce:	c1 e0 0a             	shl    $0xa,%eax
  79b3d1:	0f b6 d2             	movzbl %dl,%edx
  79b3d4:	c1 e2 09             	shl    $0x9,%edx
  79b3d7:	01 d0                	add    %edx,%eax
  79b3d9:	05 00 c0 c2 6e       	add    $0x6ec2c000,%eax
  79b3de:	09 c8                	or     %ecx,%eax
  79b3e0:	0f ba e0 09          	bt     $0x9,%eax
  79b3e4:	b8 00 00 00 00       	mov    $0x0,%eax
  79b3e9:	83 d0 3b             	adc    $0x3b,%eax
  79b3ec:	39 c1                	cmp    %eax,%ecx
  79b3ee:	ba 00 00 00 00       	mov    $0x0,%edx
  79b3f3:	0f 46 c2             	cmovbe %edx,%eax
  79b3f6:	29 c1                	sub    %eax,%ecx
  79b3f8:	69 c1 0c 01 00 00    	imul   $0x10c,%ecx,%eax
  79b3fe:	05 5c 1f 00 00       	add    $0x1f5c,%eax
  79b403:	c1 e8 0d             	shr    $0xd,%eax
  79b406:	69 c0 4d 0f 00 00    	imul   $0xf4d,%eax,%eax
  79b40c:	05 e6 70 00 00       	add    $0x70e6,%eax
  79b411:	c1 e8 07             	shr    $0x7,%eax
  79b414:	29 c1                	sub    %eax,%ecx
  79b416:	84 db                	test   %bl,%bl
  79b418:	48 8b 6c 24 48       	mov    0x48(%rsp),%rbp
  79b41d:	0f 85 1e 02 00 00    	jne    79b641 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x7c1>
  79b423:	41 8d 85 d3 01 ae ff 	lea    -0x51fe2d(%r13),%eax
  79b42a:	3d db 8a 90 ff       	cmp    $0xff908adb,%eax
  79b42f:	0f 86 0c 02 00 00    	jbe    79b641 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x7c1>
  79b435:	41 8d 95 49 a0 b3 33 	lea    0x33b3a049(%r13),%edx
  79b43c:	48 0f af 54 24 18    	imul   0x18(%rsp),%rdx
  79b442:	48 89 d0             	mov    %rdx,%rax
  79b445:	48 c1 e8 0f          	shr    $0xf,%rax
  79b449:	48 c1 ea 2f          	shr    $0x2f,%rdx
  79b44d:	3d 54 e9 8e 02       	cmp    $0x28ee954,%eax
  79b452:	0f 93 c0             	setae  %al
  79b455:	f6 c2 03             	test   $0x3,%dl
  79b458:	40 0f 94 c6          	sete   %sil
  79b45c:	45 84 e4             	test   %r12b,%r12b
  79b45f:	74 0d                	je     79b46e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x5ee>
  79b461:	0f b6 f9             	movzbl %cl,%edi
  79b464:	41 0f b6 cc          	movzbl %r12b,%ecx
  79b468:	44 38 e7             	cmp    %r12b,%dil
  79b46b:	0f 42 cf             	cmovb  %edi,%ecx
  79b46e:	40 08 f0             	or     %sil,%al
  79b471:	89 d6                	mov    %edx,%esi
  79b473:	c1 ee 02             	shr    $0x2,%esi
  79b476:	44 01 ea             	add    %r13d,%edx
  79b479:	81 c2 49 a0 b3 33    	add    $0x33b3a049,%edx
  79b47f:	29 f2                	sub    %esi,%edx
  79b481:	be 98 83 6d b3       	mov    $0xb36d8398,%esi
  79b486:	48 0f af d6          	imul   %rsi,%rdx
  79b48a:	48 89 d6             	mov    %rdx,%rsi
  79b48d:	48 c1 ee 08          	shr    $0x8,%rsi
  79b491:	48 c1 ea 28          	shr    $0x28,%rdx
  79b495:	89 f6                	mov    %esi,%esi
  79b497:	48 69 f6 b5 05 00 00 	imul   $0x5b5,%rsi,%rsi
  79b49e:	48 c1 ee 22          	shr    $0x22,%rsi
  79b4a2:	0f b6 c0             	movzbl %al,%eax
  79b4a5:	01 f0                	add    %esi,%eax
  79b4a7:	c1 e2 0a             	shl    $0xa,%edx
  79b4aa:	8d 34 02             	lea    (%rdx,%rax,1),%esi
  79b4ad:	81 c6 00 c0 c2 6e    	add    $0x6ec2c000,%esi
  79b4b3:	c1 fe 0a             	sar    $0xa,%esi
  79b4b6:	8d 46 ff             	lea    -0x1(%rsi),%eax
  79b4b9:	3d 0e 27 00 00       	cmp    $0x270e,%eax
  79b4be:	0f 87 b5 01 00 00    	ja     79b679 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x7f9>
  79b4c4:	69 fe d7 03 00 02    	imul   $0x20003d7,%esi,%edi
  79b4ca:	81 e7 0f 7c 00 06    	and    $0x6007c0f,%edi
  79b4d0:	8d 41 ff             	lea    -0x1(%rcx),%eax
  79b4d3:	3c 1c                	cmp    $0x1c,%al
  79b4d5:	0f 83 d7 00 00 00    	jae    79b5b2 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x732>
  79b4db:	81 ff 01 7c 00 00    	cmp    $0x7c01,%edi
  79b4e1:	48 8d 15 30 1a 8c ff 	lea    -0x73e5d0(%rip),%rdx        # 5cf18 <anon.2ee3456a854d82334a7fe8d0f75b9b72.897.llvm.7884694975234415344>
  79b4e8:	48 8d 05 41 1a 8c ff 	lea    -0x73e5bf(%rip),%rax        # 5cf30 <anon.2ee3456a854d82334a7fe8d0f75b9b72.897.llvm.7884694975234415344+0x18>
  79b4ef:	48 0f 42 d0          	cmovb  %rax,%rdx
  79b4f3:	0f b6 c1             	movzbl %cl,%eax
  79b4f6:	48 8b 4c 24 50       	mov    0x50(%rsp),%rcx
  79b4fb:	66 03 44 4a fe       	add    -0x2(%rdx,%rcx,2),%ax
  79b500:	49 ff c7             	inc    %r15
  79b503:	48 8b 7c 24 30       	mov    0x30(%rsp),%rdi
  79b508:	4c 89 7f 28          	mov    %r15,0x28(%rdi)
  79b50c:	4c 8b 64 24 40       	mov    0x40(%rsp),%r12
  79b511:	4d 39 e7             	cmp    %r12,%r15
  79b514:	75 2a                	jne    79b540 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x6c0>
  79b516:	48 c7 47 28 00 00 00 	movq   $0x0,0x28(%rdi)
  79b51d:	00 
  79b51e:	44 8b 6c 24 14       	mov    0x14(%rsp),%r13d
  79b523:	44 03 6c 24 0c       	add    0xc(%rsp),%r13d
  79b528:	8b 5c 24 10          	mov    0x10(%rsp),%ebx
  79b52c:	0f 80 47 01 00 00    	jo     79b679 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x7f9>
  79b532:	44 89 6f 3c          	mov    %r13d,0x3c(%rdi)
  79b536:	45 31 ff             	xor    %r15d,%r15d
  79b539:	eb 0e                	jmp    79b549 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x6c9>
  79b53b:	0f 1f 44 00 00       	nopl   0x0(%rax,%rax,1)
  79b540:	8b 5c 24 10          	mov    0x10(%rsp),%ebx
  79b544:	44 8b 6c 24 14       	mov    0x14(%rsp),%r13d
  79b549:	c1 e6 0a             	shl    $0xa,%esi
  79b54c:	0f b7 c0             	movzwl %ax,%eax
  79b54f:	09 c6                	or     %eax,%esi
  79b551:	c1 ee 0a             	shr    $0xa,%esi
  79b554:	25 ff 01 00 00       	and    $0x1ff,%eax
  79b559:	81 c6 3f 42 0f 00    	add    $0xf423f,%esi
  79b55f:	48 69 ce 29 5c 8f 02 	imul   $0x28f5c29,%rsi,%rcx
  79b566:	48 c1 e9 20          	shr    $0x20,%rcx
  79b56a:	69 d6 b5 05 00 00    	imul   $0x5b5,%esi,%edx
  79b570:	c1 ea 02             	shr    $0x2,%edx
  79b573:	48 69 f6 0b d7 a3 00 	imul   $0xa3d70b,%rsi,%rsi
  79b57a:	48 c1 ee 20          	shr    $0x20,%rsi
  79b57e:	29 c8                	sub    %ecx,%eax
  79b580:	01 f0                	add    %esi,%eax
  79b582:	01 c2                	add    %eax,%edx
  79b584:	81 c2 41 de 2f ea    	add    $0xea2fde41,%edx
  79b58a:	39 54 24 28          	cmp    %edx,0x28(%rsp)
  79b58e:	0f 94 c0             	sete   %al
  79b591:	3b 54 24 2c          	cmp    0x2c(%rsp),%edx
  79b595:	0f 8c 65 fa ff ff    	jl     79b000 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x180>
  79b59b:	39 da                	cmp    %ebx,%edx
  79b59d:	0f 8f 5d fa ff ff    	jg     79b000 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x180>
  79b5a3:	22 44 24 0a          	and    0xa(%rsp),%al
  79b5a7:	0f 85 53 fa ff ff    	jne    79b000 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x180>
  79b5ad:	e9 ce 00 00 00       	jmp    79b680 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x800>
  79b5b2:	8d 51 e3             	lea    -0x1d(%rcx),%edx
  79b5b5:	31 c0                	xor    %eax,%eax
  79b5b7:	80 fa 02             	cmp    $0x2,%dl
  79b5ba:	0f 87 de f8 ff ff    	ja     79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b5c0:	81 ff 01 7c 00 00    	cmp    $0x7c01,%edi
  79b5c6:	0f 92 c2             	setb   %dl
  79b5c9:	45 89 c8             	mov    %r9d,%r8d
  79b5cc:	41 c0 e8 03          	shr    $0x3,%r8b
  79b5d0:	45 30 c8             	xor    %r9b,%r8b
  79b5d3:	41 80 c8 1e          	or     $0x1e,%r8b
  79b5d7:	80 ca 1c             	or     $0x1c,%dl
  79b5da:	41 80 f9 02          	cmp    $0x2,%r9b
  79b5de:	45 0f b6 c0          	movzbl %r8b,%r8d
  79b5e2:	44 0f b6 ca          	movzbl %dl,%r9d
  79b5e6:	45 0f 45 c8          	cmovne %r8d,%r9d
  79b5ea:	44 38 c9             	cmp    %r9b,%cl
  79b5ed:	0f 86 e8 fe ff ff    	jbe    79b4db <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x65b>
  79b5f3:	e9 a6 f8 ff ff       	jmp    79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b5f8:	b8 b2 07 00 00       	mov    $0x7b2,%eax
  79b5fd:	e9 4c fa ff ff       	jmp    79b04e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1ce>
  79b602:	40 b7 01             	mov    $0x1,%dil
  79b605:	41 8d 8d d3 01 ae ff 	lea    -0x51fe2d(%r13),%ecx
  79b60c:	81 f9 dc 8a 90 ff    	cmp    $0xff908adc,%ecx
  79b612:	0f 83 cf fb ff ff    	jae    79b1e7 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x367>
  79b618:	b9 b2 07 00 00       	mov    $0x7b2,%ecx
  79b61d:	45 31 c9             	xor    %r9d,%r9d
  79b620:	8d 57 ff             	lea    -0x1(%rdi),%edx
  79b623:	80 fa 0b             	cmp    $0xb,%dl
  79b626:	0f 86 3a fc ff ff    	jbe    79b266 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x3e6>
  79b62c:	e9 6d f8 ff ff       	jmp    79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b631:	49 89 ef             	mov    %rbp,%r15
  79b634:	84 db                	test   %bl,%bl
  79b636:	48 8b 6c 24 48       	mov    0x48(%rsp),%rbp
  79b63b:	0f 84 e2 fd ff ff    	je     79b423 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x5a3>
  79b641:	45 84 e4             	test   %r12b,%r12b
  79b644:	74 0d                	je     79b653 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x7d3>
  79b646:	0f b6 c1             	movzbl %cl,%eax
  79b649:	44 38 e1             	cmp    %r12b,%cl
  79b64c:	41 0f b6 cc          	movzbl %r12b,%ecx
  79b650:	0f 42 c8             	cmovb  %eax,%ecx
  79b653:	be b2 07 00 00       	mov    $0x7b2,%esi
  79b658:	e9 67 fe ff ff       	jmp    79b4c4 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x644>
  79b65d:	b9 b2 07 00 00       	mov    $0x7b2,%ecx
  79b662:	40 b7 01             	mov    $0x1,%dil
  79b665:	41 b1 01             	mov    $0x1,%r9b
  79b668:	8d 57 ff             	lea    -0x1(%rdi),%edx
  79b66b:	80 fa 0b             	cmp    $0xb,%dl
  79b66e:	0f 86 f2 fb ff ff    	jbe    79b266 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x3e6>
  79b674:	e9 25 f8 ff ff       	jmp    79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b679:	31 c0                	xor    %eax,%eax
  79b67b:	e9 1e f8 ff ff       	jmp    79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b680:	c7 47 08 01 00 00 00 	movl   $0x1,0x8(%rdi)
  79b687:	89 57 0c             	mov    %edx,0xc(%rdi)
  79b68a:	eb 05                	jmp    79b691 <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x811>
  79b68c:	89 0f                	mov    %ecx,(%rdi)
  79b68e:	89 47 04             	mov    %eax,0x4(%rdi)
  79b691:	b8 01 00 00 00       	mov    $0x1,%eax
  79b696:	e9 03 f8 ff ff       	jmp    79ae9e <<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next+0x1e>
  79b69b:	48 8d 15 2e 81 2e 00 	lea    0x2e812e(%rip),%rdx        # a837d0 <anon.2ee3456a854d82334a7fe8d0f75b9b72.2242.llvm.7884694975234415344+0xb60>
  79b6a2:	4c 89 ff             	mov    %r15,%rdi
  79b6a5:	4c 89 e6             	mov    %r12,%rsi
  79b6a8:	ff 15 62 78 2f 00    	call   *0x2f7862(%rip)        # a92f10 <_DYNAMIC+0x270>

Disassembly of section .init:

Disassembly of section .fini:

Disassembly of section .plt:
