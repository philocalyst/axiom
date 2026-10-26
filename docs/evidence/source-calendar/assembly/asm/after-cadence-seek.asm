
/workspace/axiom-scheduler-root-integration/release-artifacts/axiom:     file format elf64-x86-64


Disassembly of section .text:

0000000000652460 <<axiom_kernel::model::Cadence>::seek>:
  652460:	55                   	push   %rbp
  652461:	41 57                	push   %r15
  652463:	41 56                	push   %r14
  652465:	41 55                	push   %r13
  652467:	41 54                	push   %r12
  652469:	53                   	push   %rbx
  65246a:	50                   	push   %rax
  65246b:	89 d3                	mov    %edx,%ebx
  65246d:	39 ca                	cmp    %ecx,%edx
  65246f:	0f 4f ca             	cmovg  %edx,%ecx
  652472:	85 ff                	test   %edi,%edi
  652474:	0f 84 47 03 00 00    	je     6527c1 <<axiom_kernel::model::Cadence>::seek+0x361>
  65247a:	41 be 01 00 00 00    	mov    $0x1,%r14d
  652480:	83 ff 01             	cmp    $0x1,%edi
  652483:	75 09                	jne    65248e <<axiom_kernel::model::Cadence>::seek+0x2e>
  652485:	83 fe 01             	cmp    $0x1,%esi
  652488:	83 d6 00             	adc    $0x0,%esi
  65248b:	49 89 f6             	mov    %rsi,%r14
  65248e:	ba 98 83 6d b3       	mov    $0xb36d8398,%edx
  652493:	89 cf                	mov    %ecx,%edi
  652495:	81 c7 8c 3d 25 00    	add    $0x253d8c,%edi
  65249b:	41 0f 90 c1          	seto   %r9b
  65249f:	b8 b2 07 00 00       	mov    $0x7b2,%eax
  6524a4:	41 ba b2 07 00 00    	mov    $0x7b2,%r10d
  6524aa:	0f 80 8c 00 00 00    	jo     65253c <<axiom_kernel::model::Cadence>::seek+0xdc>
  6524b0:	8d b7 d3 01 ae ff    	lea    -0x51fe2d(%rdi),%esi
  6524b6:	41 ba b2 07 00 00    	mov    $0x7b2,%r10d
  6524bc:	81 fe dc 8a 90 ff    	cmp    $0xff908adc,%esi
  6524c2:	72 78                	jb     65253c <<axiom_kernel::model::Cadence>::seek+0xdc>
  6524c4:	8d b7 49 a0 b3 33    	lea    0x33b3a049(%rdi),%esi
  6524ca:	4c 8d 82 5b 97 3e 32 	lea    0x323e975b(%rdx),%r8
  6524d1:	49 0f af f0          	imul   %r8,%rsi
  6524d5:	49 89 f0             	mov    %rsi,%r8
  6524d8:	49 c1 e8 0f          	shr    $0xf,%r8
  6524dc:	48 c1 ee 2f          	shr    $0x2f,%rsi
  6524e0:	41 81 f8 54 e9 8e 02 	cmp    $0x28ee954,%r8d
  6524e7:	41 0f 93 c0          	setae  %r8b
  6524eb:	40 f6 c6 03          	test   $0x3,%sil
  6524ef:	41 0f 94 c2          	sete   %r10b
  6524f3:	45 08 c2             	or     %r8b,%r10b
  6524f6:	44 8d 04 37          	lea    (%rdi,%rsi,1),%r8d
  6524fa:	41 81 c0 49 a0 b3 33 	add    $0x33b3a049,%r8d
  652501:	c1 ee 02             	shr    $0x2,%esi
  652504:	41 29 f0             	sub    %esi,%r8d
  652507:	4c 0f af c2          	imul   %rdx,%r8
  65250b:	4c 89 c6             	mov    %r8,%rsi
  65250e:	48 c1 ee 08          	shr    $0x8,%rsi
  652512:	49 c1 e8 28          	shr    $0x28,%r8
  652516:	89 f6                	mov    %esi,%esi
  652518:	48 69 f6 b5 05 00 00 	imul   $0x5b5,%rsi,%rsi
  65251f:	48 c1 ee 22          	shr    $0x22,%rsi
  652523:	45 0f b6 d2          	movzbl %r10b,%r10d
  652527:	41 01 f2             	add    %esi,%r10d
  65252a:	41 c1 e0 0a          	shl    $0xa,%r8d
  65252e:	45 01 c2             	add    %r8d,%r10d
  652531:	41 81 c2 00 c0 c2 6e 	add    $0x6ec2c000,%r10d
  652538:	41 c1 fa 0a          	sar    $0xa,%r10d
  65253c:	89 de                	mov    %ebx,%esi
  65253e:	81 c6 8c 3d 25 00    	add    $0x253d8c,%esi
  652544:	41 0f 90 c0          	seto   %r8b
  652548:	0f 80 84 00 00 00    	jo     6525d2 <<axiom_kernel::model::Cadence>::seek+0x172>
  65254e:	44 8d 9e d3 01 ae ff 	lea    -0x51fe2d(%rsi),%r11d
  652555:	41 81 fb dc 8a 90 ff 	cmp    $0xff908adc,%r11d
  65255c:	72 74                	jb     6525d2 <<axiom_kernel::model::Cadence>::seek+0x172>
  65255e:	8d 86 49 a0 b3 33    	lea    0x33b3a049(%rsi),%eax
  652564:	4c 8d 9a 5b 97 3e 32 	lea    0x323e975b(%rdx),%r11
  65256b:	49 0f af c3          	imul   %r11,%rax
  65256f:	49 89 c3             	mov    %rax,%r11
  652572:	49 c1 eb 0f          	shr    $0xf,%r11
  652576:	48 c1 e8 2f          	shr    $0x2f,%rax
  65257a:	41 81 fb 54 e9 8e 02 	cmp    $0x28ee954,%r11d
  652581:	41 0f 93 c3          	setae  %r11b
  652585:	a8 03                	test   $0x3,%al
  652587:	40 0f 94 c5          	sete   %bpl
  65258b:	44 08 dd             	or     %r11b,%bpl
  65258e:	44 8d 1c 06          	lea    (%rsi,%rax,1),%r11d
  652592:	41 81 c3 49 a0 b3 33 	add    $0x33b3a049,%r11d
  652599:	c1 e8 02             	shr    $0x2,%eax
  65259c:	41 29 c3             	sub    %eax,%r11d
  65259f:	4c 0f af da          	imul   %rdx,%r11
  6525a3:	4c 89 d8             	mov    %r11,%rax
  6525a6:	48 c1 e8 08          	shr    $0x8,%rax
  6525aa:	49 c1 eb 28          	shr    $0x28,%r11
  6525ae:	89 c0                	mov    %eax,%eax
  6525b0:	48 69 c0 b5 05 00 00 	imul   $0x5b5,%rax,%rax
  6525b7:	48 c1 e8 22          	shr    $0x22,%rax
  6525bb:	44 0f b6 fd          	movzbl %bpl,%r15d
  6525bf:	41 01 c7             	add    %eax,%r15d
  6525c2:	41 c1 e3 0a          	shl    $0xa,%r11d
  6525c6:	43 8d 04 3b          	lea    (%r11,%r15,1),%eax
  6525ca:	05 00 c0 c2 6e       	add    $0x6ec2c000,%eax
  6525cf:	c1 f8 0a             	sar    $0xa,%eax
  6525d2:	41 29 c2             	sub    %eax,%r10d
  6525d5:	41 c1 e2 02          	shl    $0x2,%r10d
  6525d9:	47 8d 1c 52          	lea    (%r10,%r10,2),%r11d
  6525dd:	b8 01 00 00 00       	mov    $0x1,%eax
  6525e2:	41 ba 01 00 00 00    	mov    $0x1,%r10d
  6525e8:	45 84 c9             	test   %r9b,%r9b
  6525eb:	0f 85 dc 00 00 00    	jne    6526cd <<axiom_kernel::model::Cadence>::seek+0x26d>
  6525f1:	44 8d 8f d3 01 ae ff 	lea    -0x51fe2d(%rdi),%r9d
  6525f8:	41 81 f9 dc 8a 90 ff 	cmp    $0xff908adc,%r9d
  6525ff:	0f 82 c8 00 00 00    	jb     6526cd <<axiom_kernel::model::Cadence>::seek+0x26d>
  652605:	44 8d 97 49 a0 b3 33 	lea    0x33b3a049(%rdi),%r10d
  65260c:	4c 8d 8a 5b 97 3e 32 	lea    0x323e975b(%rdx),%r9
  652613:	4d 0f af d1          	imul   %r9,%r10
  652617:	4d 89 d1             	mov    %r10,%r9
  65261a:	49 c1 e9 0f          	shr    $0xf,%r9
  65261e:	49 c1 ea 2f          	shr    $0x2f,%r10
  652622:	41 81 f9 54 e9 8e 02 	cmp    $0x28ee954,%r9d
  652629:	41 0f 93 c1          	setae  %r9b
  65262d:	41 f6 c2 03          	test   $0x3,%r10b
  652631:	40 0f 94 c5          	sete   %bpl
  652635:	44 08 cd             	or     %r9b,%bpl
  652638:	46 8d 0c 17          	lea    (%rdi,%r10,1),%r9d
  65263c:	41 81 c1 49 a0 b3 33 	add    $0x33b3a049,%r9d
  652643:	44 89 d7             	mov    %r10d,%edi
  652646:	c1 ef 02             	shr    $0x2,%edi
  652649:	41 29 f9             	sub    %edi,%r9d
  65264c:	4c 0f af ca          	imul   %rdx,%r9
  652650:	4c 89 cf             	mov    %r9,%rdi
  652653:	48 c1 ef 08          	shr    $0x8,%rdi
  652657:	49 c1 e9 28          	shr    $0x28,%r9
  65265b:	89 ff                	mov    %edi,%edi
  65265d:	48 69 ff b5 05 00 00 	imul   $0x5b5,%rdi,%rdi
  652664:	48 c1 ef 22          	shr    $0x22,%rdi
  652668:	44 0f b6 d5          	movzbl %bpl,%r10d
  65266c:	44 01 d7             	add    %r10d,%edi
  65266f:	41 f6 c1 03          	test   $0x3,%r9b
  652673:	40 0f 94 c5          	sete   %bpl
  652677:	41 20 ea             	and    %bpl,%r10b
  65267a:	41 c1 e1 0a          	shl    $0xa,%r9d
  65267e:	45 0f b6 d2          	movzbl %r10b,%r10d
  652682:	41 c1 e2 09          	shl    $0x9,%r10d
  652686:	45 01 d1             	add    %r10d,%r9d
  652689:	41 81 c1 00 c0 c2 6e 	add    $0x6ec2c000,%r9d
  652690:	41 09 f9             	or     %edi,%r9d
  652693:	45 31 d2             	xor    %r10d,%r10d
  652696:	41 0f ba e1 09       	bt     $0x9,%r9d
  65269b:	41 b9 00 00 00 00    	mov    $0x0,%r9d
  6526a1:	41 83 d1 3b          	adc    $0x3b,%r9d
  6526a5:	45 31 ff             	xor    %r15d,%r15d
  6526a8:	44 39 cf             	cmp    %r9d,%edi
  6526ab:	45 0f 46 ca          	cmovbe %r10d,%r9d
  6526af:	41 0f 97 c7          	seta   %r15b
  6526b3:	44 29 cf             	sub    %r9d,%edi
  6526b6:	69 ff 0c 01 00 00    	imul   $0x10c,%edi,%edi
  6526bc:	81 c7 5c 1f 00 00    	add    $0x1f5c,%edi
  6526c2:	c1 ef 0d             	shr    $0xd,%edi
  6526c5:	42 8d 3c 7f          	lea    (%rdi,%r15,2),%edi
  6526c9:	44 0f b6 d7          	movzbl %dil,%r10d
  6526cd:	49 63 fb             	movslq %r11d,%rdi
  6526d0:	45 84 c0             	test   %r8b,%r8b
  6526d3:	0f 85 c2 00 00 00    	jne    65279b <<axiom_kernel::model::Cadence>::seek+0x33b>
  6526d9:	44 8d 86 d3 01 ae ff 	lea    -0x51fe2d(%rsi),%r8d
  6526e0:	41 81 f8 dc 8a 90 ff 	cmp    $0xff908adc,%r8d
  6526e7:	0f 82 ae 00 00 00    	jb     65279b <<axiom_kernel::model::Cadence>::seek+0x33b>
  6526ed:	8d 86 49 a0 b3 33    	lea    0x33b3a049(%rsi),%eax
  6526f3:	4c 8d 82 5b 97 3e 32 	lea    0x323e975b(%rdx),%r8
  6526fa:	49 0f af c0          	imul   %r8,%rax
  6526fe:	49 89 c0             	mov    %rax,%r8
  652701:	49 c1 e8 0f          	shr    $0xf,%r8
  652705:	48 c1 e8 2f          	shr    $0x2f,%rax
  652709:	41 81 f8 54 e9 8e 02 	cmp    $0x28ee954,%r8d
  652710:	41 0f 93 c0          	setae  %r8b
  652714:	a8 03                	test   $0x3,%al
  652716:	41 0f 94 c1          	sete   %r9b
  65271a:	45 08 c1             	or     %r8b,%r9b
  65271d:	01 c6                	add    %eax,%esi
  65271f:	81 c6 49 a0 b3 33    	add    $0x33b3a049,%esi
  652725:	c1 e8 02             	shr    $0x2,%eax
  652728:	29 c6                	sub    %eax,%esi
  65272a:	48 0f af f2          	imul   %rdx,%rsi
  65272e:	48 89 f0             	mov    %rsi,%rax
  652731:	48 c1 e8 08          	shr    $0x8,%rax
  652735:	48 c1 ee 28          	shr    $0x28,%rsi
  652739:	89 c0                	mov    %eax,%eax
  65273b:	48 69 c0 b5 05 00 00 	imul   $0x5b5,%rax,%rax
  652742:	48 c1 e8 22          	shr    $0x22,%rax
  652746:	41 0f b6 d1          	movzbl %r9b,%edx
  65274a:	01 d0                	add    %edx,%eax
  65274c:	40 f6 c6 03          	test   $0x3,%sil
  652750:	41 0f 94 c0          	sete   %r8b
  652754:	44 20 c2             	and    %r8b,%dl
  652757:	c1 e6 0a             	shl    $0xa,%esi
  65275a:	0f b6 d2             	movzbl %dl,%edx
  65275d:	c1 e2 09             	shl    $0x9,%edx
  652760:	01 f2                	add    %esi,%edx
  652762:	81 c2 00 c0 c2 6e    	add    $0x6ec2c000,%edx
  652768:	09 c2                	or     %eax,%edx
  65276a:	31 f6                	xor    %esi,%esi
  65276c:	0f ba e2 09          	bt     $0x9,%edx
  652770:	ba 00 00 00 00       	mov    $0x0,%edx
  652775:	83 d2 3b             	adc    $0x3b,%edx
  652778:	45 31 c0             	xor    %r8d,%r8d
  65277b:	39 d0                	cmp    %edx,%eax
  65277d:	0f 46 d6             	cmovbe %esi,%edx
  652780:	41 0f 97 c0          	seta   %r8b
  652784:	29 d0                	sub    %edx,%eax
  652786:	69 c0 0c 01 00 00    	imul   $0x10c,%eax,%eax
  65278c:	05 5c 1f 00 00       	add    $0x1f5c,%eax
  652791:	c1 e8 0d             	shr    $0xd,%eax
  652794:	42 8d 04 40          	lea    (%rax,%r8,2),%eax
  652798:	0f b6 c0             	movzbl %al,%eax
  65279b:	49 bf 00 00 00 00 ff 	movabs $0xffffffff00000000,%r15
  6527a2:	ff ff ff 
  6527a5:	4c 01 f7             	add    %r14,%rdi
  6527a8:	48 f7 d0             	not    %rax
  6527ab:	4c 01 d0             	add    %r10,%rax
  6527ae:	48 01 f8             	add    %rdi,%rax
  6527b1:	48 89 c2             	mov    %rax,%rdx
  6527b4:	48 c1 ea 20          	shr    $0x20,%rdx
  6527b8:	74 4f                	je     652809 <<axiom_kernel::model::Cadence>::seek+0x3a9>
  6527ba:	48 99                	cqto
  6527bc:	49 f7 fe             	idiv   %r14
  6527bf:	eb 4d                	jmp    65280e <<axiom_kernel::model::Cadence>::seek+0x3ae>
  6527c1:	31 ed                	xor    %ebp,%ebp
  6527c3:	85 f6                	test   %esi,%esi
  6527c5:	0f 84 b0 00 00 00    	je     65287b <<axiom_kernel::model::Cadence>::seek+0x41b>
  6527cb:	48 bf 00 00 00 00 ff 	movabs $0xffffffff00000000,%rdi
  6527d2:	ff ff ff 
  6527d5:	29 d9                	sub    %ebx,%ecx
  6527d7:	48 63 c1             	movslq %ecx,%rax
  6527da:	89 f6                	mov    %esi,%esi
  6527dc:	48 8d 0c 06          	lea    (%rsi,%rax,1),%rcx
  6527e0:	48 ff c9             	dec    %rcx
  6527e3:	48 89 c8             	mov    %rcx,%rax
  6527e6:	48 c1 e8 20          	shr    $0x20,%rax
  6527ea:	74 7a                	je     652866 <<axiom_kernel::model::Cadence>::seek+0x406>
  6527ec:	48 89 c8             	mov    %rcx,%rax
  6527ef:	48 99                	cqto
  6527f1:	48 f7 fe             	idiv   %rsi
  6527f4:	48 29 d1             	sub    %rdx,%rcx
  6527f7:	48 8d 81 00 00 00 80 	lea    -0x80000000(%rcx),%rax
  6527fe:	48 39 f8             	cmp    %rdi,%rax
  652801:	0f 83 87 00 00 00    	jae    65288e <<axiom_kernel::model::Cadence>::seek+0x42e>
  652807:	eb 72                	jmp    65287b <<axiom_kernel::model::Cadence>::seek+0x41b>
  652809:	31 d2                	xor    %edx,%edx
  65280b:	41 f7 f6             	div    %r14d
  65280e:	48 89 c6             	mov    %rax,%rsi
  652811:	49 0f af f6          	imul   %r14,%rsi
  652815:	48 8d 96 00 00 00 80 	lea    -0x80000000(%rsi),%rdx
  65281c:	31 ed                	xor    %ebp,%ebp
  65281e:	4c 39 fa             	cmp    %r15,%rdx
  652821:	72 58                	jb     65287b <<axiom_kernel::model::Cadence>::seek+0x41b>
  652823:	49 89 c4             	mov    %rax,%r12
  652826:	41 89 cd             	mov    %ecx,%r13d
  652829:	89 df                	mov    %ebx,%edi
  65282b:	ff 15 97 15 44 00    	call   *0x441597(%rip)        # a93dc8 <_DYNAMIC+0x1308>
  652831:	83 f8 01             	cmp    $0x1,%eax
  652834:	75 45                	jne    65287b <<axiom_kernel::model::Cadence>::seek+0x41b>
  652836:	44 39 ea             	cmp    %r13d,%edx
  652839:	7d 22                	jge    65285d <<axiom_kernel::model::Cadence>::seek+0x3fd>
  65283b:	4c 89 e6             	mov    %r12,%rsi
  65283e:	48 ff c6             	inc    %rsi
  652841:	49 0f af f6          	imul   %r14,%rsi
  652845:	48 8d 86 00 00 00 80 	lea    -0x80000000(%rsi),%rax
  65284c:	4c 39 f8             	cmp    %r15,%rax
  65284f:	72 2a                	jb     65287b <<axiom_kernel::model::Cadence>::seek+0x41b>
  652851:	89 df                	mov    %ebx,%edi
  652853:	ff 15 6f 15 44 00    	call   *0x44156f(%rip)        # a93dc8 <_DYNAMIC+0x1308>
  652859:	89 c5                	mov    %eax,%ebp
  65285b:	eb 05                	jmp    652862 <<axiom_kernel::model::Cadence>::seek+0x402>
  65285d:	bd 01 00 00 00       	mov    $0x1,%ebp
  652862:	89 d3                	mov    %edx,%ebx
  652864:	eb 15                	jmp    65287b <<axiom_kernel::model::Cadence>::seek+0x41b>
  652866:	89 c8                	mov    %ecx,%eax
  652868:	31 d2                	xor    %edx,%edx
  65286a:	f7 f6                	div    %esi
  65286c:	48 29 d1             	sub    %rdx,%rcx
  65286f:	48 8d 81 00 00 00 80 	lea    -0x80000000(%rcx),%rax
  652876:	48 39 f8             	cmp    %rdi,%rax
  652879:	73 13                	jae    65288e <<axiom_kernel::model::Cadence>::seek+0x42e>
  65287b:	89 e8                	mov    %ebp,%eax
  65287d:	89 da                	mov    %ebx,%edx
  65287f:	48 83 c4 08          	add    $0x8,%rsp
  652883:	5b                   	pop    %rbx
  652884:	41 5c                	pop    %r12
  652886:	41 5d                	pop    %r13
  652888:	41 5e                	pop    %r14
  65288a:	41 5f                	pop    %r15
  65288c:	5d                   	pop    %rbp
  65288d:	c3                   	ret
  65288e:	01 cb                	add    %ecx,%ebx
  652890:	70 e9                	jo     65287b <<axiom_kernel::model::Cadence>::seek+0x41b>
  652892:	89 d8                	mov    %ebx,%eax
  652894:	05 3a f9 0a 00       	add    $0xaf93a,%eax
  652899:	31 ed                	xor    %ebp,%ebp
  65289b:	3d db b9 37 00       	cmp    $0x37b9db,%eax
  6528a0:	40 0f 92 c5          	setb   %bpl
  6528a4:	eb d5                	jmp    65287b <<axiom_kernel::model::Cadence>::seek+0x41b>

Disassembly of section .init:

Disassembly of section .fini:

Disassembly of section .plt:
