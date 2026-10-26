
/workspace/axiom-scheduler-root-integration/release-artifacts/axiom:     file format elf64-x86-64


Disassembly of section .text:

0000000000655150 <<axiom_kernel::model::Landing>::land>:
  655150:	55                   	push   %rbp
  655151:	41 57                	push   %r15
  655153:	41 56                	push   %r14
  655155:	41 55                	push   %r13
  655157:	41 54                	push   %r12
  655159:	53                   	push   %rbx
  65515a:	50                   	push   %rax
  65515b:	41 be 98 83 6d b3    	mov    $0xb36d8398,%r14d
  655161:	89 fb                	mov    %edi,%ebx
  655163:	c1 eb 08             	shr    $0x8,%ebx
  655166:	40 84 ff             	test   %dil,%dil
  655169:	74 37                	je     6551a2 <<axiom_kernel::model::Landing>::land+0x52>
  65516b:	40 0f b6 c7          	movzbl %dil,%eax
  65516f:	83 f8 01             	cmp    $0x1,%eax
  655172:	0f 85 4c 02 00 00    	jne    6553c4 <<axiom_kernel::model::Landing>::land+0x274>
  655178:	c1 ef 10             	shr    $0x10,%edi
  65517b:	81 c6 8c 3d 25 00    	add    $0x253d8c,%esi
  655181:	0f 80 55 05 00 00    	jo     6556dc <<axiom_kernel::model::Landing>::land+0x58c>
  655187:	41 89 df             	mov    %ebx,%r15d
  65518a:	89 fb                	mov    %edi,%ebx
  65518c:	8d 86 d3 01 ae ff    	lea    -0x51fe2d(%rsi),%eax
  655192:	3d dc 8a 90 ff       	cmp    $0xff908adc,%eax
  655197:	0f 83 d8 00 00 00    	jae    655275 <<axiom_kernel::model::Landing>::land+0x125>
  65519d:	e9 de 04 00 00       	jmp    655680 <<axiom_kernel::model::Landing>::land+0x530>
  6551a2:	81 c6 8c 3d 25 00    	add    $0x253d8c,%esi
  6551a8:	0f 80 1e 05 00 00    	jo     6556cc <<axiom_kernel::model::Landing>::land+0x57c>
  6551ae:	8d 86 d3 01 ae ff    	lea    -0x51fe2d(%rsi),%eax
  6551b4:	3d dc 8a 90 ff       	cmp    $0xff908adc,%eax
  6551b9:	0f 82 ad 04 00 00    	jb     65566c <<axiom_kernel::model::Landing>::land+0x51c>
  6551bf:	8d 86 49 a0 b3 33    	lea    0x33b3a049(%rsi),%eax
  6551c5:	49 8d 8e 5b 97 3e 32 	lea    0x323e975b(%r14),%rcx
  6551cc:	48 0f af c1          	imul   %rcx,%rax
  6551d0:	48 89 c1             	mov    %rax,%rcx
  6551d3:	48 c1 e9 0f          	shr    $0xf,%rcx
  6551d7:	48 c1 e8 2f          	shr    $0x2f,%rax
  6551db:	81 f9 54 e9 8e 02    	cmp    $0x28ee954,%ecx
  6551e1:	0f 93 c1             	setae  %cl
  6551e4:	a8 03                	test   $0x3,%al
  6551e6:	0f 94 c2             	sete   %dl
  6551e9:	08 ca                	or     %cl,%dl
  6551eb:	8d 0c 06             	lea    (%rsi,%rax,1),%ecx
  6551ee:	81 c1 49 a0 b3 33    	add    $0x33b3a049,%ecx
  6551f4:	c1 e8 02             	shr    $0x2,%eax
  6551f7:	29 c1                	sub    %eax,%ecx
  6551f9:	49 0f af ce          	imul   %r14,%rcx
  6551fd:	48 89 c8             	mov    %rcx,%rax
  655200:	48 c1 e8 08          	shr    $0x8,%rax
  655204:	48 c1 e9 28          	shr    $0x28,%rcx
  655208:	89 c0                	mov    %eax,%eax
  65520a:	48 69 c0 b5 05 00 00 	imul   $0x5b5,%rax,%rax
  655211:	48 c1 e8 22          	shr    $0x22,%rax
  655215:	0f b6 d2             	movzbl %dl,%edx
  655218:	01 d0                	add    %edx,%eax
  65521a:	f6 c1 03             	test   $0x3,%cl
  65521d:	40 0f 94 c7          	sete   %dil
  655221:	40 20 fa             	and    %dil,%dl
  655224:	c1 e1 0a             	shl    $0xa,%ecx
  655227:	0f b6 d2             	movzbl %dl,%edx
  65522a:	c1 e2 09             	shl    $0x9,%edx
  65522d:	01 d1                	add    %edx,%ecx
  65522f:	81 c1 00 c0 c2 6e    	add    $0x6ec2c000,%ecx
  655235:	09 c1                	or     %eax,%ecx
  655237:	31 d2                	xor    %edx,%edx
  655239:	0f ba e1 09          	bt     $0x9,%ecx
  65523d:	b9 00 00 00 00       	mov    $0x0,%ecx
  655242:	83 d1 3b             	adc    $0x3b,%ecx
  655245:	31 ff                	xor    %edi,%edi
  655247:	39 c8                	cmp    %ecx,%eax
  655249:	40 0f 97 c7          	seta   %dil
  65524d:	0f 46 ca             	cmovbe %edx,%ecx
  655250:	29 c8                	sub    %ecx,%eax
  655252:	69 c0 0c 01 00 00    	imul   $0x10c,%eax,%eax
  655258:	05 5c 1f 00 00       	add    $0x1f5c,%eax
  65525d:	c1 e8 0d             	shr    $0xd,%eax
  655260:	44 8d 3c 78          	lea    (%rax,%rdi,2),%r15d
  655264:	8d 86 d3 01 ae ff    	lea    -0x51fe2d(%rsi),%eax
  65526a:	3d dc 8a 90 ff       	cmp    $0xff908adc,%eax
  65526f:	0f 82 0b 04 00 00    	jb     655680 <<axiom_kernel::model::Landing>::land+0x530>
  655275:	8d 86 49 a0 b3 33    	lea    0x33b3a049(%rsi),%eax
  65527b:	49 8d 8e 5b 97 3e 32 	lea    0x323e975b(%r14),%rcx
  655282:	48 0f af c1          	imul   %rcx,%rax
  655286:	48 89 c1             	mov    %rax,%rcx
  655289:	48 c1 e9 0f          	shr    $0xf,%rcx
  65528d:	48 c1 e8 2f          	shr    $0x2f,%rax
  655291:	81 f9 54 e9 8e 02    	cmp    $0x28ee954,%ecx
  655297:	0f 93 c1             	setae  %cl
  65529a:	a8 03                	test   $0x3,%al
  65529c:	0f 94 c2             	sete   %dl
  65529f:	08 ca                	or     %cl,%dl
  6552a1:	8d 0c 06             	lea    (%rsi,%rax,1),%ecx
  6552a4:	81 c1 49 a0 b3 33    	add    $0x33b3a049,%ecx
  6552aa:	c1 e8 02             	shr    $0x2,%eax
  6552ad:	29 c1                	sub    %eax,%ecx
  6552af:	49 0f af ce          	imul   %r14,%rcx
  6552b3:	48 89 c8             	mov    %rcx,%rax
  6552b6:	48 c1 e8 08          	shr    $0x8,%rax
  6552ba:	48 c1 e9 28          	shr    $0x28,%rcx
  6552be:	89 c0                	mov    %eax,%eax
  6552c0:	48 69 c0 b5 05 00 00 	imul   $0x5b5,%rax,%rax
  6552c7:	48 c1 e8 22          	shr    $0x22,%rax
  6552cb:	0f b6 d2             	movzbl %dl,%edx
  6552ce:	01 c2                	add    %eax,%edx
  6552d0:	c1 e1 0a             	shl    $0xa,%ecx
  6552d3:	01 d1                	add    %edx,%ecx
  6552d5:	81 c1 00 c0 c2 6e    	add    $0x6ec2c000,%ecx
  6552db:	c1 f9 0a             	sar    $0xa,%ecx
  6552de:	31 ed                	xor    %ebp,%ebp
  6552e0:	41 8d 57 ff          	lea    -0x1(%r15),%edx
  6552e4:	31 c0                	xor    %eax,%eax
  6552e6:	80 fa 0b             	cmp    $0xb,%dl
  6552e9:	0f 87 55 03 00 00    	ja     655644 <<axiom_kernel::model::Landing>::land+0x4f4>
  6552ef:	8d 79 ff             	lea    -0x1(%rcx),%edi
  6552f2:	81 ff 0e 27 00 00    	cmp    $0x270e,%edi
  6552f8:	0f 87 46 03 00 00    	ja     655644 <<axiom_kernel::model::Landing>::land+0x4f4>
  6552fe:	49 89 f4             	mov    %rsi,%r12
  655301:	69 c1 d7 03 00 02    	imul   $0x20003d7,%ecx,%eax
  655307:	25 0f 7c 00 06       	and    $0x6007c0f,%eax
  65530c:	3d 01 7c 00 00       	cmp    $0x7c01,%eax
  655311:	41 0f b6 d7          	movzbl %r15b,%edx
  655315:	48 8d 35 14 7c a0 ff 	lea    -0x5f83ec(%rip),%rsi        # 5cf30 <anon.dd1264bba7d19b624c30c79c98883a2b.897.llvm.10900088167393645339+0x18>
  65531c:	4c 8d 2d f5 7b a0 ff 	lea    -0x5f840b(%rip),%r13        # 5cf18 <anon.dd1264bba7d19b624c30c79c98883a2b.897.llvm.10900088167393645339>
  655323:	4c 89 e8             	mov    %r13,%rax
  655326:	48 0f 42 c6          	cmovb  %rsi,%rax
  65532a:	48 89 14 24          	mov    %rdx,(%rsp)
  65532e:	0f b7 44 50 fe       	movzwl -0x2(%rax,%rdx,2),%eax
  655333:	ff c0                	inc    %eax
  655335:	c1 e1 0a             	shl    $0xa,%ecx
  655338:	0f b7 d0             	movzwl %ax,%edx
  65533b:	09 ca                	or     %ecx,%edx
  65533d:	c1 ea 0a             	shr    $0xa,%edx
  655340:	25 ff 01 00 00       	and    $0x1ff,%eax
  655345:	81 c2 3f 42 0f 00    	add    $0xf423f,%edx
  65534b:	48 69 ca 29 5c 8f 02 	imul   $0x28f5c29,%rdx,%rcx
  655352:	48 c1 e9 20          	shr    $0x20,%rcx
  655356:	69 f2 b5 05 00 00    	imul   $0x5b5,%edx,%esi
  65535c:	c1 ee 02             	shr    $0x2,%esi
  65535f:	48 69 d2 0b d7 a3 00 	imul   $0xa3d70b,%rdx,%rdx
  655366:	48 c1 ea 20          	shr    $0x20,%rdx
  65536a:	29 c8                	sub    %ecx,%eax
  65536c:	01 d0                	add    %edx,%eax
  65536e:	8d 3c 06             	lea    (%rsi,%rax,1),%edi
  655371:	81 c7 41 de 2f ea    	add    $0xea2fde41,%edi
  655377:	ff 15 eb ee 43 00    	call   *0x43eeeb(%rip)        # a94268 <_DYNAMIC+0x17a8>
  65537d:	89 c7                	mov    %eax,%edi
  65537f:	be 01 00 00 00       	mov    $0x1,%esi
  655384:	ff 15 3e ea 43 00    	call   *0x43ea3e(%rip)        # a93dc8 <_DYNAMIC+0x1308>
  65538a:	83 f8 01             	cmp    $0x1,%eax
  65538d:	0f 85 b7 00 00 00    	jne    65544a <<axiom_kernel::model::Landing>::land+0x2fa>
  655393:	ff ca                	dec    %edx
  655395:	0f 90 c1             	seto   %cl
  655398:	8d 82 5f 3f d3 ff    	lea    -0x2cc0a1(%rdx),%eax
  65539e:	3d 25 46 c8 ff       	cmp    $0xffc84625,%eax
  6553a3:	0f 92 c0             	setb   %al
  6553a6:	08 c8                	or     %cl,%al
  6553a8:	81 c2 8c 3d 25 00    	add    $0x253d8c,%edx
  6553ae:	0f 90 c1             	seto   %cl
  6553b1:	84 c0                	test   %al,%al
  6553b3:	be 2c fe 51 00       	mov    $0x51fe2c,%esi
  6553b8:	0f 44 f2             	cmove  %edx,%esi
  6553bb:	f6 d0                	not    %al
  6553bd:	20 c8                	and    %cl,%al
  6553bf:	e9 8d 00 00 00       	jmp    655451 <<axiom_kernel::model::Landing>::land+0x301>
  6553c4:	0f b7 c3             	movzwl %bx,%eax
  6553c7:	0f b6 c0             	movzbl %al,%eax
  6553ca:	8d 4e 03             	lea    0x3(%rsi),%ecx
  6553cd:	48 63 c9             	movslq %ecx,%rcx
  6553d0:	48 69 c9 93 24 49 92 	imul   $0xffffffff92492493,%rcx,%rcx
  6553d7:	48 c1 e9 20          	shr    $0x20,%rcx
  6553db:	01 f1                	add    %esi,%ecx
  6553dd:	83 c1 03             	add    $0x3,%ecx
  6553e0:	89 ca                	mov    %ecx,%edx
  6553e2:	c1 ea 1f             	shr    $0x1f,%edx
  6553e5:	c1 f9 02             	sar    $0x2,%ecx
  6553e8:	01 d1                	add    %edx,%ecx
  6553ea:	8d 14 cd 00 00 00 00 	lea    0x0(,%rcx,8),%edx
  6553f1:	29 d1                	sub    %edx,%ecx
  6553f3:	01 f1                	add    %esi,%ecx
  6553f5:	83 c1 03             	add    $0x3,%ecx
  6553f8:	29 c8                	sub    %ecx,%eax
  6553fa:	c1 f9 1f             	sar    $0x1f,%ecx
  6553fd:	81 e1 f9 ff 00 00    	and    $0xfff9,%ecx
  655403:	01 c1                	add    %eax,%ecx
  655405:	0f bf c1             	movswl %cx,%eax
  655408:	69 c0 25 49 00 00    	imul   $0x4925,%eax,%eax
  65540e:	89 c2                	mov    %eax,%edx
  655410:	c1 ea 1f             	shr    $0x1f,%edx
  655413:	c1 f8 11             	sar    $0x11,%eax
  655416:	01 d0                	add    %edx,%eax
  655418:	8d 14 c5 00 00 00 00 	lea    0x0(,%rax,8),%edx
  65541f:	29 d0                	sub    %edx,%eax
  655421:	01 c8                	add    %ecx,%eax
  655423:	98                   	cwtl
  655424:	8d 50 07             	lea    0x7(%rax),%edx
  655427:	66 85 c0             	test   %ax,%ax
  65542a:	0f 49 d0             	cmovns %eax,%edx
  65542d:	01 f2                	add    %esi,%edx
  65542f:	8d 82 3a f9 0a 00    	lea    0xaf93a(%rdx),%eax
  655435:	0f 91 c1             	setno  %cl
  655438:	3d db b9 37 00       	cmp    $0x37b9db,%eax
  65543d:	0f 92 c0             	setb   %al
  655440:	20 c8                	and    %cl,%al
  655442:	0f b6 c0             	movzbl %al,%eax
  655445:	e9 fa 01 00 00       	jmp    655644 <<axiom_kernel::model::Landing>::land+0x4f4>
  65544a:	be 2c fe 51 00       	mov    $0x51fe2c,%esi
  65544f:	31 c0                	xor    %eax,%eax
  655451:	b1 01                	mov    $0x1,%cl
  655453:	a8 01                	test   $0x1,%al
  655455:	0f 85 c4 00 00 00    	jne    65551f <<axiom_kernel::model::Landing>::land+0x3cf>
  65545b:	8d 96 d3 01 ae ff    	lea    -0x51fe2d(%rsi),%edx
  655461:	81 fa dc 8a 90 ff    	cmp    $0xff908adc,%edx
  655467:	0f 82 b2 00 00 00    	jb     65551f <<axiom_kernel::model::Landing>::land+0x3cf>
  65546d:	8d 8e 49 a0 b3 33    	lea    0x33b3a049(%rsi),%ecx
  655473:	49 8d 96 5b 97 3e 32 	lea    0x323e975b(%r14),%rdx
  65547a:	48 0f af ca          	imul   %rdx,%rcx
  65547e:	48 89 ca             	mov    %rcx,%rdx
  655481:	48 c1 ea 0f          	shr    $0xf,%rdx
  655485:	48 c1 e9 2f          	shr    $0x2f,%rcx
  655489:	81 fa 54 e9 8e 02    	cmp    $0x28ee954,%edx
  65548f:	0f 93 c2             	setae  %dl
  655492:	f6 c1 03             	test   $0x3,%cl
  655495:	40 0f 94 c7          	sete   %dil
  655499:	40 08 d7             	or     %dl,%dil
  65549c:	8d 14 0e             	lea    (%rsi,%rcx,1),%edx
  65549f:	81 c2 49 a0 b3 33    	add    $0x33b3a049,%edx
  6554a5:	c1 e9 02             	shr    $0x2,%ecx
  6554a8:	29 ca                	sub    %ecx,%edx
  6554aa:	49 0f af d6          	imul   %r14,%rdx
  6554ae:	48 89 d1             	mov    %rdx,%rcx
  6554b1:	48 c1 e9 08          	shr    $0x8,%rcx
  6554b5:	48 c1 ea 28          	shr    $0x28,%rdx
  6554b9:	89 c9                	mov    %ecx,%ecx
  6554bb:	48 69 c9 b5 05 00 00 	imul   $0x5b5,%rcx,%rcx
  6554c2:	48 c1 e9 22          	shr    $0x22,%rcx
  6554c6:	40 0f b6 f7          	movzbl %dil,%esi
  6554ca:	01 f1                	add    %esi,%ecx
  6554cc:	f6 c2 03             	test   $0x3,%dl
  6554cf:	40 0f 94 c7          	sete   %dil
  6554d3:	40 20 fe             	and    %dil,%sil
  6554d6:	c1 e2 0a             	shl    $0xa,%edx
  6554d9:	40 0f b6 f6          	movzbl %sil,%esi
  6554dd:	c1 e6 09             	shl    $0x9,%esi
  6554e0:	01 f2                	add    %esi,%edx
  6554e2:	81 c2 00 c0 c2 6e    	add    $0x6ec2c000,%edx
  6554e8:	09 ca                	or     %ecx,%edx
  6554ea:	31 f6                	xor    %esi,%esi
  6554ec:	0f ba e2 09          	bt     $0x9,%edx
  6554f0:	ba 00 00 00 00       	mov    $0x0,%edx
  6554f5:	83 d2 3b             	adc    $0x3b,%edx
  6554f8:	39 d1                	cmp    %edx,%ecx
  6554fa:	0f 46 d6             	cmovbe %esi,%edx
  6554fd:	29 d1                	sub    %edx,%ecx
  6554ff:	69 d1 0c 01 00 00    	imul   $0x10c,%ecx,%edx
  655505:	81 c2 5c 1f 00 00    	add    $0x1f5c,%edx
  65550b:	c1 ea 0d             	shr    $0xd,%edx
  65550e:	69 d2 4d 0f 00 00    	imul   $0xf4d,%edx,%edx
  655514:	81 c2 e6 70 00 00    	add    $0x70e6,%edx
  65551a:	c1 ea 07             	shr    $0x7,%edx
  65551d:	29 d1                	sub    %edx,%ecx
  65551f:	40 84 ed             	test   %bpl,%bpl
  655522:	0f 85 2b 01 00 00    	jne    655653 <<axiom_kernel::model::Landing>::land+0x503>
  655528:	41 8d 94 24 d3 01 ae 	lea    -0x51fe2d(%r12),%edx
  65552f:	ff 
  655530:	81 fa db 8a 90 ff    	cmp    $0xff908adb,%edx
  655536:	0f 86 17 01 00 00    	jbe    655653 <<axiom_kernel::model::Landing>::land+0x503>
  65553c:	41 8d 94 24 49 a0 b3 	lea    0x33b3a049(%r12),%edx
  655543:	33 
  655544:	49 8d b6 5b 97 3e 32 	lea    0x323e975b(%r14),%rsi
  65554b:	48 0f af d6          	imul   %rsi,%rdx
  65554f:	48 89 d6             	mov    %rdx,%rsi
  655552:	48 c1 ee 0f          	shr    $0xf,%rsi
  655556:	48 c1 ea 2f          	shr    $0x2f,%rdx
  65555a:	81 fe 54 e9 8e 02    	cmp    $0x28ee954,%esi
  655560:	40 0f 93 c6          	setae  %sil
  655564:	f6 c2 03             	test   $0x3,%dl
  655567:	40 0f 94 c7          	sete   %dil
  65556b:	40 08 f7             	or     %sil,%dil
  65556e:	41 8d 04 14          	lea    (%r12,%rdx,1),%eax
  655572:	05 49 a0 b3 33       	add    $0x33b3a049,%eax
  655577:	c1 ea 02             	shr    $0x2,%edx
  65557a:	29 d0                	sub    %edx,%eax
  65557c:	49 0f af c6          	imul   %r14,%rax
  655580:	48 89 c2             	mov    %rax,%rdx
  655583:	48 c1 ea 08          	shr    $0x8,%rdx
  655587:	48 c1 e8 28          	shr    $0x28,%rax
  65558b:	89 d2                	mov    %edx,%edx
  65558d:	48 69 d2 b5 05 00 00 	imul   $0x5b5,%rdx,%rdx
  655594:	48 c1 ea 22          	shr    $0x22,%rdx
  655598:	40 0f b6 f7          	movzbl %dil,%esi
  65559c:	01 d6                	add    %edx,%esi
  65559e:	c1 e0 0a             	shl    $0xa,%eax
  6555a1:	01 c6                	add    %eax,%esi
  6555a3:	81 c6 00 c0 c2 6e    	add    $0x6ec2c000,%esi
  6555a9:	c1 fe 0a             	sar    $0xa,%esi
  6555ac:	84 db                	test   %bl,%bl
  6555ae:	74 0b                	je     6555bb <<axiom_kernel::model::Landing>::land+0x46b>
  6555b0:	0f b6 c1             	movzbl %cl,%eax
  6555b3:	0f b6 cb             	movzbl %bl,%ecx
  6555b6:	38 d8                	cmp    %bl,%al
  6555b8:	0f 42 c8             	cmovb  %eax,%ecx
  6555bb:	8d 46 ff             	lea    -0x1(%rsi),%eax
  6555be:	3d 0f 27 00 00       	cmp    $0x270f,%eax
  6555c3:	73 7d                	jae    655642 <<axiom_kernel::model::Landing>::land+0x4f2>
  6555c5:	69 fe d7 03 00 02    	imul   $0x20003d7,%esi,%edi
  6555cb:	81 e7 0f 7c 00 06    	and    $0x6007c0f,%edi
  6555d1:	8d 41 ff             	lea    -0x1(%rcx),%eax
  6555d4:	3c 1c                	cmp    $0x1c,%al
  6555d6:	0f 83 ae 00 00 00    	jae    65568a <<axiom_kernel::model::Landing>::land+0x53a>
  6555dc:	81 ff 01 7c 00 00    	cmp    $0x7c01,%edi
  6555e2:	48 8d 05 47 79 a0 ff 	lea    -0x5f86b9(%rip),%rax        # 5cf30 <anon.dd1264bba7d19b624c30c79c98883a2b.897.llvm.10900088167393645339+0x18>
  6555e9:	4c 0f 42 e8          	cmovb  %rax,%r13
  6555ed:	0f b6 c1             	movzbl %cl,%eax
  6555f0:	48 8b 0c 24          	mov    (%rsp),%rcx
  6555f4:	66 41 03 44 4d fe    	add    -0x2(%r13,%rcx,2),%ax
  6555fa:	c1 e6 0a             	shl    $0xa,%esi
  6555fd:	0f b7 c0             	movzwl %ax,%eax
  655600:	09 c6                	or     %eax,%esi
  655602:	c1 ee 0a             	shr    $0xa,%esi
  655605:	25 ff 01 00 00       	and    $0x1ff,%eax
  65560a:	81 c6 3f 42 0f 00    	add    $0xf423f,%esi
  655610:	48 69 ce 29 5c 8f 02 	imul   $0x28f5c29,%rsi,%rcx
  655617:	48 c1 e9 20          	shr    $0x20,%rcx
  65561b:	69 d6 b5 05 00 00    	imul   $0x5b5,%esi,%edx
  655621:	c1 ea 02             	shr    $0x2,%edx
  655624:	48 69 f6 0b d7 a3 00 	imul   $0xa3d70b,%rsi,%rsi
  65562b:	48 c1 ee 20          	shr    $0x20,%rsi
  65562f:	29 c8                	sub    %ecx,%eax
  655631:	01 f0                	add    %esi,%eax
  655633:	01 c2                	add    %eax,%edx
  655635:	81 c2 41 de 2f ea    	add    $0xea2fde41,%edx
  65563b:	b8 01 00 00 00       	mov    $0x1,%eax
  655640:	eb 02                	jmp    655644 <<axiom_kernel::model::Landing>::land+0x4f4>
  655642:	31 c0                	xor    %eax,%eax
  655644:	48 83 c4 08          	add    $0x8,%rsp
  655648:	5b                   	pop    %rbx
  655649:	41 5c                	pop    %r12
  65564b:	41 5d                	pop    %r13
  65564d:	41 5e                	pop    %r14
  65564f:	41 5f                	pop    %r15
  655651:	5d                   	pop    %rbp
  655652:	c3                   	ret
  655653:	84 db                	test   %bl,%bl
  655655:	74 0b                	je     655662 <<axiom_kernel::model::Landing>::land+0x512>
  655657:	0f b6 c1             	movzbl %cl,%eax
  65565a:	38 d9                	cmp    %bl,%cl
  65565c:	0f b6 cb             	movzbl %bl,%ecx
  65565f:	0f 42 c8             	cmovb  %eax,%ecx
  655662:	be b2 07 00 00       	mov    $0x7b2,%esi
  655667:	e9 59 ff ff ff       	jmp    6555c5 <<axiom_kernel::model::Landing>::land+0x475>
  65566c:	41 b7 01             	mov    $0x1,%r15b
  65566f:	8d 86 d3 01 ae ff    	lea    -0x51fe2d(%rsi),%eax
  655675:	3d dc 8a 90 ff       	cmp    $0xff908adc,%eax
  65567a:	0f 83 f5 fb ff ff    	jae    655275 <<axiom_kernel::model::Landing>::land+0x125>
  655680:	b9 b2 07 00 00       	mov    $0x7b2,%ecx
  655685:	e9 54 fc ff ff       	jmp    6552de <<axiom_kernel::model::Landing>::land+0x18e>
  65568a:	8d 51 e3             	lea    -0x1d(%rcx),%edx
  65568d:	31 c0                	xor    %eax,%eax
  65568f:	80 fa 02             	cmp    $0x2,%dl
  655692:	77 b0                	ja     655644 <<axiom_kernel::model::Landing>::land+0x4f4>
  655694:	81 ff 01 7c 00 00    	cmp    $0x7c01,%edi
  65569a:	0f 92 c2             	setb   %dl
  65569d:	45 89 f8             	mov    %r15d,%r8d
  6556a0:	41 c0 e8 03          	shr    $0x3,%r8b
  6556a4:	45 30 f8             	xor    %r15b,%r8b
  6556a7:	41 80 c8 1e          	or     $0x1e,%r8b
  6556ab:	80 ca 1c             	or     $0x1c,%dl
  6556ae:	41 80 ff 02          	cmp    $0x2,%r15b
  6556b2:	45 0f b6 c0          	movzbl %r8b,%r8d
  6556b6:	44 0f b6 ca          	movzbl %dl,%r9d
  6556ba:	45 0f 45 c8          	cmovne %r8d,%r9d
  6556be:	44 38 c9             	cmp    %r9b,%cl
  6556c1:	0f 86 15 ff ff ff    	jbe    6555dc <<axiom_kernel::model::Landing>::land+0x48c>
  6556c7:	e9 78 ff ff ff       	jmp    655644 <<axiom_kernel::model::Landing>::land+0x4f4>
  6556cc:	b9 b2 07 00 00       	mov    $0x7b2,%ecx
  6556d1:	41 b7 01             	mov    $0x1,%r15b
  6556d4:	40 b5 01             	mov    $0x1,%bpl
  6556d7:	e9 04 fc ff ff       	jmp    6552e0 <<axiom_kernel::model::Landing>::land+0x190>
  6556dc:	b9 b2 07 00 00       	mov    $0x7b2,%ecx
  6556e1:	40 b5 01             	mov    $0x1,%bpl
  6556e4:	41 89 df             	mov    %ebx,%r15d
  6556e7:	89 fb                	mov    %edi,%ebx
  6556e9:	e9 f2 fb ff ff       	jmp    6552e0 <<axiom_kernel::model::Landing>::land+0x190>

Disassembly of section .init:

Disassembly of section .fini:

Disassembly of section .plt:
