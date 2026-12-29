00000000000130b0 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>>:
   130b0:	d102c3ff 	sub	sp, sp, #0xb0
   130b4:	a9057bfd 	stp	x29, x30, [sp, #80]
   130b8:	a9066ffc 	stp	x28, x27, [sp, #96]
   130bc:	a90767fa 	stp	x26, x25, [sp, #112]
   130c0:	a9085ff8 	stp	x24, x23, [sp, #128]
   130c4:	a90957f6 	stp	x22, x21, [sp, #144]
   130c8:	a90a4ff4 	stp	x20, x19, [sp, #160]
   130cc:	910143fd 	add	x29, sp, #0x50
   130d0:	a9415818 	ldp	x24, x22, [x0, #16]
   130d4:	aa0003f4 	mov	x20, x0
   130d8:	aa0803f7 	mov	x23, x8
   130dc:	d346fec9 	lsr	x9, x22, #6
   130e0:	91000533 	add	x19, x9, #0x1
   130e4:	d37df275 	lsl	x21, x19, #3
   130e8:	94004816 	bl	25140 <__rustc::__rust_no_alloc_shim_is_unstable_v2>
   130ec:	aa1503e0 	mov	x0, x21
   130f0:	52800101 	mov	w1, #0x8                   	// #8
   130f4:	9400480f 	bl	25130 <__rustc::__rust_alloc>
   130f8:	b4000e60 	cbz	x0, 132c4 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x214>
   130fc:	a9004ff7 	stp	x23, x19, [sp]
   13100:	f9401297 	ldr	x23, [x20, #32]
   13104:	a9017fe0 	stp	x0, xzr, [sp, #16]
   13108:	b4000e57 	cbz	x23, 132d0 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x220>
   1310c:	9142b709 	add	x9, x24, #0xad, lsl #12
   13110:	f9400298 	ldr	x24, [x20]
   13114:	aa1f03e8 	mov	x8, xzr
   13118:	aa1f03f3 	mov	x19, xzr
   1311c:	913abd39 	add	x25, x9, #0xeaf
   13120:	910083f5 	add	x21, sp, #0x20
   13124:	91000509 	add	x9, x8, #0x1
   13128:	f81e83a8 	stur	x8, [x29, #-24]
   1312c:	eb17013f 	cmp	x9, x23
   13130:	f9400300 	ldr	x0, [x24]
   13134:	9a8807fa 	csinc	x26, xzr, x8, eq	// eq = none
   13138:	d10063a1 	sub	x1, x29, #0x18
   1313c:	94003f4f 	bl	22e78 <<nos_platform::data::shared::ReadHandle<t19_generic::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>>>::with_entry::<u64, t19_generic::run<u64>::{closure#0}::{closure#0}>>
   13140:	f100041f 	cmp	x0, #0x1
   13144:	54000b20 	b.eq	132a8 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x1f8>  // b.none
   13148:	f90013e1 	str	x1, [sp, #32]
   1314c:	91000673 	add	x19, x19, #0x1
   13150:	aa1a03e8 	mov	x8, x26
   13154:	f120027f 	cmp	x19, #0x800
   13158:	54fffe61 	b.ne	13124 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x74>  // b.any
   1315c:	f9400680 	ldr	x0, [x20, #8]
   13160:	9401018b 	bl	5378c <<std::sync::barrier::Barrier>::wait>
   13164:	9400fc59 	bl	522c8 <<std::time::Instant>::now>
   13168:	f90013e0 	str	x0, [sp, #32]
   1316c:	b9002be1 	str	w1, [sp, #40]
   13170:	b4000716 	cbz	x22, 13250 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x1a0>
   13174:	d28fe5bb 	mov	x27, #0x7f2d                	// #32557
   13178:	aa1f03fa 	mov	x26, xzr
   1317c:	d280003c 	mov	x28, #0x1                   	// #1
   13180:	f2a992bb 	movk	x27, #0x4c95, lsl #16
   13184:	f2de85bb 	movk	x27, #0xf42d, lsl #32
   13188:	f2eb0a3b 	movk	x27, #0x5851, lsl #48
   1318c:	14000016 	b	131e4 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x134>
   13190:	52994008 	mov	w8, #0xca00                	// #51712
   13194:	f9400be9 	ldr	x9, [sp, #16]
   13198:	9100066a 	add	x10, x19, #0x1
   1319c:	72a77348 	movk	w8, #0x3b9a, lsl #16
   131a0:	9b087ea8 	mul	x8, x21, x8
   131a4:	8b344108 	add	x8, x8, w20, uxtw
   131a8:	f8337928 	str	x8, [x9, x19, lsl #3]
   131ac:	f9000fea 	str	x10, [sp, #24]
   131b0:	9100075a 	add	x26, x26, #0x1
   131b4:	eb1a02df 	cmp	x22, x26
   131b8:	54000161 	b.ne	131e4 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x134>  // b.any
   131bc:	14000025 	b	13250 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x1a0>
   131c0:	f9400300 	ldr	x0, [x24]
   131c4:	d10083a1 	sub	x1, x29, #0x20
   131c8:	94003f2c 	bl	22e78 <<nos_platform::data::shared::ReadHandle<t19_generic::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>>>::with_entry::<u64, t19_generic::run<u64>::{closure#0}::{closure#0}>>
   131cc:	370006e0 	tbnz	w0, #0, 132a8 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x1f8>
   131d0:	f81e83a1 	stur	x1, [x29, #-24]
   131d4:	d10063a8 	sub	x8, x29, #0x18
   131d8:	9100075a 	add	x26, x26, #0x1
   131dc:	eb1a02df 	cmp	x22, x26
   131e0:	54000380 	b.eq	13250 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x1a0>  // b.none
   131e4:	9b1b7339 	madd	x25, x25, x27, x28
   131e8:	f240175f 	tst	x26, #0x3f
   131ec:	d350ff28 	lsr	x8, x25, #16
   131f0:	9ad70909 	udiv	x9, x8, x23
   131f4:	9b17a128 	msub	x8, x9, x23, x8
   131f8:	f81e03a8 	stur	x8, [x29, #-32]
   131fc:	54fffe21 	b.ne	131c0 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x110>  // b.any
   13200:	9400fc32 	bl	522c8 <<std::time::Instant>::now>
   13204:	f81e83a0 	stur	x0, [x29, #-24]
   13208:	b81f03a1 	stur	w1, [x29, #-16]
   1320c:	f9400300 	ldr	x0, [x24]
   13210:	d10083a1 	sub	x1, x29, #0x20
   13214:	94003f19 	bl	22e78 <<nos_platform::data::shared::ReadHandle<t19_generic::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>>>::with_entry::<u64, t19_generic::run<u64>::{closure#0}::{closure#0}>>
   13218:	37000480 	tbnz	w0, #0, 132a8 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x1f8>
   1321c:	f81f83a1 	stur	x1, [x29, #-8]
   13220:	d10023a8 	sub	x8, x29, #0x8
   13224:	d10063a0 	sub	x0, x29, #0x18
   13228:	9400fc58 	bl	52388 <<std::time::Instant>::elapsed>
   1322c:	f9400ff3 	ldr	x19, [sp, #24]
   13230:	f94007e8 	ldr	x8, [sp, #8]
   13234:	aa0003f5 	mov	x21, x0
   13238:	2a0103f4 	mov	w20, w1
   1323c:	eb08027f 	cmp	x19, x8
   13240:	54fffa81 	b.ne	13190 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0xe0>  // b.any
   13244:	910023e0 	add	x0, sp, #0x8
   13248:	97ffd34e 	bl	7f80 <<alloc::raw_vec::RawVec<u64>>::grow_one>
   1324c:	17ffffd1 	b	13190 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0xe0>
   13250:	a940d3f3 	ldp	x19, x20, [sp, #8]
   13254:	f9400ff5 	ldr	x21, [sp, #24]
   13258:	910083e0 	add	x0, sp, #0x20
   1325c:	9400fc4b 	bl	52388 <<std::time::Instant>::elapsed>
   13260:	52994008 	mov	w8, #0xca00                	// #51712
   13264:	f94003ea 	ldr	x10, [sp]
   13268:	72a77348 	movk	w8, #0x3b9a, lsl #16
   1326c:	9b087c09 	mul	x9, x0, x8
   13270:	a9005153 	stp	x19, x20, [x10]
   13274:	f9000955 	str	x21, [x10, #16]
   13278:	9bc87c08 	umulh	x8, x0, x8
   1327c:	ab214129 	adds	x9, x9, w1, uxtw
   13280:	9a883508 	cinc	x8, x8, cs	// cs = hs, nlast
   13284:	a9022149 	stp	x9, x8, [x10, #32]
   13288:	a94a4ff4 	ldp	x20, x19, [sp, #160]
   1328c:	a94957f6 	ldp	x22, x21, [sp, #144]
   13290:	a9485ff8 	ldp	x24, x23, [sp, #128]
   13294:	a94767fa 	ldp	x26, x25, [sp, #112]
   13298:	a9466ffc 	ldp	x28, x27, [sp, #96]
   1329c:	a9457bfd 	ldp	x29, x30, [sp, #80]
   132a0:	9102c3ff 	add	sp, sp, #0xb0
   132a4:	d65f03c0 	ret
   132a8:	90000380 	adrp	x0, 83000 <anon.b53011c704d236ddfc6db72e5ade6000.19.llvm.5267854074796823971+0x1c14>
   132ac:	9118c000 	add	x0, x0, #0x630
   132b0:	90000542 	adrp	x2, bb000 <__abi_tag+0x12140>
   132b4:	91348042 	add	x2, x2, #0xd20
   132b8:	52800561 	mov	w1, #0x2b                  	// #43
   132bc:	97ffcf92 	bl	7104 <core::result::unwrap_failed::<nos_platform::data::shared::Poisoned>>
   132c0:	14000007 	b	132dc <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x22c>
   132c4:	52800100 	mov	w0, #0x8                   	// #8
   132c8:	aa1503e1 	mov	x1, x21
   132cc:	97ffe9ca 	bl	d9f4 <alloc::raw_vec::handle_error>
   132d0:	90000540 	adrp	x0, bb000 <__abi_tag+0x12140>
   132d4:	9134e000 	add	x0, x0, #0xd38
   132d8:	97ffead3 	bl	de24 <core::panicking::panic_const::panic_const_rem_by_zero>
   132dc:	d4200020 	brk	#0x1
   132e0:	b50000f3 	cbnz	x19, 132fc <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x24c>
   132e4:	1400000c 	b	13314 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x264>
   132e8:	14000002 	b	132f0 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x240>
   132ec:	14000001 	b	132f0 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x240>
   132f0:	f94007f3 	ldr	x19, [sp, #8]
   132f4:	b4000113 	cbz	x19, 13314 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_generic::measure::read_load<u64, t19_generic::run<u64>::{closure#0}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x264>
   132f8:	f9400bf4 	ldr	x20, [sp, #16]
   132fc:	d37df261 	lsl	x1, x19, #3
   13300:	aa0003f3 	mov	x19, x0
   13304:	aa1403e0 	mov	x0, x20
   13308:	52800102 	mov	w2, #0x8                   	// #8
   1330c:	9400478a 	bl	25134 <__rustc::__rust_dealloc>
   13310:	aa1303e0 	mov	x0, x19
   13314:	97ffce23 	bl	6ba0 <_Unwind_Resume@plt>

