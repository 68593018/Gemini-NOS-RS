00000000000179c4 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry>:
   179c4:	a9bc7bfd 	stp	x29, x30, [sp, #-64]!
   179c8:	f9000bf7 	str	x23, [sp, #16]
   179cc:	a90257f6 	stp	x22, x21, [sp, #32]
   179d0:	a9034ff4 	stp	x20, x19, [sp, #48]
   179d4:	910003fd 	mov	x29, sp
   179d8:	f9400017 	ldr	x23, [x0]
   179dc:	321f73e8 	mov	w8, #0x3ffffffe            	// #1073741822
   179e0:	aa0303f4 	mov	x20, x3
   179e4:	aa0203f3 	mov	x19, x2
   179e8:	aa0103f5 	mov	x21, x1
   179ec:	b94012f6 	ldr	w22, [x23, #16]
   179f0:	6b0802df 	cmp	w22, w8
   179f4:	54000922 	b.cs	17b18 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x154>  // b.hs, b.nlast
   179f8:	110006c1 	add	w1, w22, #0x1
   179fc:	910042e2 	add	x2, x23, #0x10
   17a00:	2a1603e0 	mov	w0, w22
   17a04:	9401b318 	bl	84664 <__aarch64_cas4_acq>
   17a08:	6b16001f 	cmp	w0, w22
   17a0c:	54000861 	b.ne	17b18 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x154>  // b.any
   17a10:	394062f6 	ldrb	w22, [x23, #24]
   17a14:	35000656 	cbnz	w22, 17adc <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x118>
   17a18:	f9401ee8 	ldr	x8, [x23, #56]
   17a1c:	b40004e8 	cbz	x8, 17ab8 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0xf4>
   17a20:	910102e0 	add	x0, x23, #0x40
   17a24:	aa1503e1 	mov	x1, x21
   17a28:	94000b2f 	bl	1a6e4 <<std::hash::random::RandomState as core::hash::BuildHasher>::hash_one::<&u64>>
   17a2c:	d379fc08 	lsr	x8, x0, #57
   17a30:	6f07e7e1 	movi	v1.2d, #0xffffffffffffffff
   17a34:	f94002aa 	ldr	x10, [x21]
   17a38:	aa1f03eb 	mov	x11, xzr
   17a3c:	0e010d00 	dup	v0.8b, w8
   17a40:	a94222e9 	ldp	x9, x8, [x23, #32]
   17a44:	8a08000c 	and	x12, x0, x8
   17a48:	fc6c6922 	ldr	d2, [x9, x12]
   17a4c:	2e208c43 	cmeq	v3.8b, v2.8b, v0.8b
   17a50:	9e66006d 	fmov	x13, d3
   17a54:	f201c1ad 	ands	x13, x13, #0x8080808080808080
   17a58:	54000180 	b.eq	17a88 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0xc4>  // b.none
   17a5c:	dac001ae 	rbit	x14, x13
   17a60:	dac011ce 	clz	x14, x14
   17a64:	8b4e0d8e 	add	x14, x12, x14, lsr #3
   17a68:	8a0801ce 	and	x14, x14, x8
   17a6c:	cb0e112e 	sub	x14, x9, x14, lsl #4
   17a70:	f85f01cf 	ldur	x15, [x14, #-16]
   17a74:	eb0f015f 	cmp	x10, x15
   17a78:	54000260 	b.eq	17ac4 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x100>  // b.none
   17a7c:	d10009ae 	sub	x14, x13, #0x2
   17a80:	ea0d01cd 	ands	x13, x14, x13
   17a84:	54fffec1 	b.ne	17a5c <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x98>  // b.any
   17a88:	2e218c42 	cmeq	v2.8b, v2.8b, v1.8b
   17a8c:	9e66004d 	fmov	x13, d2
   17a90:	b500018d 	cbnz	x13, 17ac0 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0xfc>
   17a94:	9100216b 	add	x11, x11, #0x8
   17a98:	8b0b0180 	add	x0, x12, x11
   17a9c:	8a08000c 	and	x12, x0, x8
   17aa0:	fc6c6922 	ldr	d2, [x9, x12]
   17aa4:	2e208c43 	cmeq	v3.8b, v2.8b, v0.8b
   17aa8:	9e66006d 	fmov	x13, d3
   17aac:	f201c1ad 	ands	x13, x13, #0x8080808080808080
   17ab0:	54fffd61 	b.ne	17a5c <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x98>  // b.any
   17ab4:	17fffff5 	b	17a88 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0xc4>
   17ab8:	aa1f03e1 	mov	x1, xzr
   17abc:	14000005 	b	17ad0 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x10c>
   17ac0:	aa1f03ee 	mov	x14, xzr
   17ac4:	d10021c8 	sub	x8, x14, #0x8
   17ac8:	f10001df 	cmp	x14, #0x0
   17acc:	9a8803e1 	csel	x1, xzr, x8, eq	// eq = none
   17ad0:	f9401288 	ldr	x8, [x20, #32]
   17ad4:	aa1303e0 	mov	x0, x19
   17ad8:	d63f0100 	blr	x8
   17adc:	910042e1 	add	x1, x23, #0x10
   17ae0:	12800000 	mov	w0, #0xffffffff            	// #-1
   17ae4:	9401b2ec 	bl	84694 <__aarch64_ldadd4_rel>
   17ae8:	51000401 	sub	w1, w0, #0x1
   17aec:	52b00008 	mov	w8, #0x80000000            	// #-2147483648
   17af0:	12017829 	and	w9, w1, #0xbfffffff
   17af4:	6b08013f 	cmp	w9, w8
   17af8:	540001a0 	b.eq	17b2c <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x168>  // b.none
   17afc:	710002df 	cmp	w22, #0x0
   17b00:	1a9f07e0 	cset	w0, ne	// ne = any
   17b04:	a9434ff4 	ldp	x20, x19, [sp, #48]
   17b08:	f9400bf7 	ldr	x23, [sp, #16]
   17b0c:	a94257f6 	ldp	x22, x21, [sp, #32]
   17b10:	a8c47bfd 	ldp	x29, x30, [sp], #64
   17b14:	d65f03c0 	ret
   17b18:	910042e0 	add	x0, x23, #0x10
   17b1c:	97ffd80a 	bl	db44 <<std::sys::sync::rwlock::futex::RwLock>::read_contended>
   17b20:	394062f6 	ldrb	w22, [x23, #24]
   17b24:	35fffdd6 	cbnz	w22, 17adc <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x118>
   17b28:	17ffffbc 	b	17a18 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x54>
   17b2c:	910042e0 	add	x0, x23, #0x10
   17b30:	97ffd8c3 	bl	de3c <<std::sys::sync::rwlock::futex::RwLock>::wake_writer_or_readers>
   17b34:	17fffff2 	b	17afc <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x138>
   17b38:	aa0003f3 	mov	x19, x0
   17b3c:	910042e1 	add	x1, x23, #0x10
   17b40:	12800000 	mov	w0, #0xffffffff            	// #-1
   17b44:	9401b2d4 	bl	84694 <__aarch64_ldadd4_rel>
   17b48:	51000401 	sub	w1, w0, #0x1
   17b4c:	52b00008 	mov	w8, #0x80000000            	// #-2147483648
   17b50:	12017829 	and	w9, w1, #0xbfffffff
   17b54:	6b08013f 	cmp	w9, w8
   17b58:	54000060 	b.eq	17b64 <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x1a0>  // b.none
   17b5c:	aa1303e0 	mov	x0, x19
   17b60:	97ffbda8 	bl	7200 <_Unwind_Resume@plt>
   17b64:	910042e0 	add	x0, x23, #0x10
   17b68:	97ffd8b5 	bl	de3c <<std::sys::sync::rwlock::futex::RwLock>::wake_writer_or_readers>
   17b6c:	17fffffc 	b	17b5c <<nos_platform::data::shared::ReadHandle<t19_public::measure::Rows<u64>, std::collections::hash::map::HashMap<u64, u64>> as nos_platform::data::reader::Basic<t19_public::measure::Rows<u64>>>::entry+0x198>
   17b70:	97ffdd4f 	bl	f0ac <core::panicking::panic_in_cleanup>

00000000000208ec <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>>:
   208ec:	d10383ff 	sub	sp, sp, #0xe0
   208f0:	a9087bfd 	stp	x29, x30, [sp, #128]
   208f4:	a9096ffc 	stp	x28, x27, [sp, #144]
   208f8:	a90a67fa 	stp	x26, x25, [sp, #160]
   208fc:	a90b5ff8 	stp	x24, x23, [sp, #176]
   20900:	a90c57f6 	stp	x22, x21, [sp, #192]
   20904:	a90d4ff4 	stp	x20, x19, [sp, #208]
   20908:	910203fd 	add	x29, sp, #0x80
   2090c:	a9412414 	ldp	x20, x9, [x0, #16]
   20910:	aa0003f7 	mov	x23, x0
   20914:	aa0803f6 	mov	x22, x8
   20918:	f9000be9 	str	x9, [sp, #16]
   2091c:	d346fd29 	lsr	x9, x9, #6
   20920:	91000533 	add	x19, x9, #0x1
   20924:	d37df275 	lsl	x21, x19, #3
   20928:	94002ecb 	bl	2c454 <__rustc::__rust_no_alloc_shim_is_unstable_v2>
   2092c:	aa1503e0 	mov	x0, x21
   20930:	52800101 	mov	w1, #0x8                   	// #8
   20934:	94002ec4 	bl	2c444 <__rustc::__rust_alloc>
   20938:	b4001760 	cbz	x0, 20c24 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x338>
   2093c:	f94012f8 	ldr	x24, [x23, #32]
   20940:	f90003f6 	str	x22, [sp]
   20944:	a90183f3 	stp	x19, x0, [sp, #24]
   20948:	f90017ff 	str	xzr, [sp, #40]
   2094c:	b4001738 	cbz	x24, 20c30 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x344>
   20950:	9142b689 	add	x9, x20, #0xad, lsl #12
   20954:	f94002f9 	ldr	x25, [x23]
   20958:	aa1f03e8 	mov	x8, xzr
   2095c:	aa1f03f3 	mov	x19, xzr
   20960:	52800036 	mov	w22, #0x1                   	// #1
   20964:	913abd3a 	add	x26, x9, #0xeaf
   20968:	d10083bb 	sub	x27, x29, #0x20
   2096c:	910103fc 	add	x28, sp, #0x40
   20970:	f0000555 	adrp	x21, cb000 <__abi_tag+0x19550>
   20974:	912be2b5 	add	x21, x21, #0xaf8
   20978:	9100c3f4 	add	x20, sp, #0x30
   2097c:	f90007f7 	str	x23, [sp, #8]
   20980:	f81c83a8 	stur	x8, [x29, #-56]
   20984:	9100050c 	add	x12, x8, #0x1
   20988:	f9400329 	ldr	x9, [x25]
   2098c:	390103f6 	strb	w22, [sp, #64]
   20990:	eb18019f 	cmp	x12, x24
   20994:	f81e03bf 	stur	xzr, [x29, #-32]
   20998:	9a8807f7 	csinc	x23, xzr, x8, eq	// eq = none
   2099c:	a9402929 	ldp	x9, x10, [x9]
   209a0:	a93f73bb 	stp	x27, x28, [x29, #-16]
   209a4:	a941294b 	ldp	x11, x10, [x10, #16]
   209a8:	d100056b 	sub	x11, x11, #0x1
   209ac:	927ced6b 	and	x11, x11, #0xfffffffffffffff0
   209b0:	8b0b0128 	add	x8, x9, x11
   209b4:	91004100 	add	x0, x8, #0x10
   209b8:	d100e3a1 	sub	x1, x29, #0x38
   209bc:	d10043a2 	sub	x2, x29, #0x10
   209c0:	aa1503e3 	mov	x3, x21
   209c4:	d63f0140 	blr	x10
   209c8:	35001200 	cbnz	w0, 20c08 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x31c>
   209cc:	b85e03a8 	ldur	w8, [x29, #-32]
   209d0:	36001008 	tbz	w8, #0, 20bd0 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x2e4>
   209d4:	f85e83a8 	ldur	x8, [x29, #-24]
   209d8:	91000673 	add	x19, x19, #0x1
   209dc:	f120027f 	cmp	x19, #0x800
   209e0:	f9001be8 	str	x8, [sp, #48]
   209e4:	aa1703e8 	mov	x8, x23
   209e8:	54fffcc1 	b.ne	20980 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x94>  // b.any
   209ec:	f94007e8 	ldr	x8, [sp, #8]
   209f0:	f9400500 	ldr	x0, [x8, #8]
   209f4:	9400e722 	bl	5a67c <<std::sync::barrier::Barrier>::wait>
   209f8:	9400e1f0 	bl	591b8 <<std::time::Instant>::now>
   209fc:	f9400be8 	ldr	x8, [sp, #16]
   20a00:	f9001be0 	str	x0, [sp, #48]
   20a04:	b9003be1 	str	w1, [sp, #56]
   20a08:	b4000b88 	cbz	x8, 20b78 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x28c>
   20a0c:	aa1f03fb 	mov	x27, xzr
   20a10:	d10083b3 	sub	x19, x29, #0x20
   20a14:	f0000554 	adrp	x20, cb000 <__abi_tag+0x19550>
   20a18:	912be294 	add	x20, x20, #0xaf8
   20a1c:	d10043bc 	sub	x28, x29, #0x10
   20a20:	14000027 	b	20abc <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x1d0>
   20a24:	52994008 	mov	w8, #0xca00                	// #51712
   20a28:	f94013e9 	ldr	x9, [sp, #32]
   20a2c:	910006ea 	add	x10, x23, #0x1
   20a30:	72a77348 	movk	w8, #0x3b9a, lsl #16
   20a34:	9b087ec8 	mul	x8, x22, x8
   20a38:	8b354108 	add	x8, x8, w21, uxtw
   20a3c:	f8377928 	str	x8, [x9, x23, lsl #3]
   20a40:	f90017ea 	str	x10, [sp, #40]
   20a44:	f9400be8 	ldr	x8, [sp, #16]
   20a48:	9100077b 	add	x27, x27, #0x1
   20a4c:	eb1b011f 	cmp	x8, x27
   20a50:	54000361 	b.ne	20abc <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x1d0>  // b.any
   20a54:	14000049 	b	20b78 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x28c>
   20a58:	f9400328 	ldr	x8, [x25]
   20a5c:	52800029 	mov	w9, #0x1                   	// #1
   20a60:	f81e03bf 	stur	xzr, [x29, #-32]
   20a64:	381c83a9 	sturb	w9, [x29, #-56]
   20a68:	a9402508 	ldp	x8, x9, [x8]
   20a6c:	a941252a 	ldp	x10, x9, [x9, #16]
   20a70:	d100054a 	sub	x10, x10, #0x1
   20a74:	927ced4a 	and	x10, x10, #0xfffffffffffffff0
   20a78:	8b0a0108 	add	x8, x8, x10
   20a7c:	d100e3aa 	sub	x10, x29, #0x38
   20a80:	a93f2bb3 	stp	x19, x10, [x29, #-16]
   20a84:	91004100 	add	x0, x8, #0x10
   20a88:	910103e1 	add	x1, sp, #0x40
   20a8c:	d10043a2 	sub	x2, x29, #0x10
   20a90:	aa1403e3 	mov	x3, x20
   20a94:	d63f0120 	blr	x9
   20a98:	35000b80 	cbnz	w0, 20c08 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x31c>
   20a9c:	b85e03a8 	ldur	w8, [x29, #-32]
   20aa0:	36000a68 	tbz	w8, #0, 20bec <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x300>
   20aa4:	f85e83a8 	ldur	x8, [x29, #-24]
   20aa8:	f81f03a8 	stur	x8, [x29, #-16]
   20aac:	f9400be8 	ldr	x8, [sp, #16]
   20ab0:	9100077b 	add	x27, x27, #0x1
   20ab4:	eb1b011f 	cmp	x8, x27
   20ab8:	54000600 	b.eq	20b78 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x28c>  // b.none
   20abc:	d28fe5a8 	mov	x8, #0x7f2d                	// #32557
   20ac0:	d2800029 	mov	x9, #0x1                   	// #1
   20ac4:	f240177f 	tst	x27, #0x3f
   20ac8:	f2a992a8 	movk	x8, #0x4c95, lsl #16
   20acc:	f2de85a8 	movk	x8, #0xf42d, lsl #32
   20ad0:	f2eb0a28 	movk	x8, #0x5851, lsl #48
   20ad4:	9b08275a 	madd	x26, x26, x8, x9
   20ad8:	d350ff48 	lsr	x8, x26, #16
   20adc:	9ad80909 	udiv	x9, x8, x24
   20ae0:	9b18a128 	msub	x8, x9, x24, x8
   20ae4:	f90023e8 	str	x8, [sp, #64]
   20ae8:	54fffb81 	b.ne	20a58 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x16c>  // b.any
   20aec:	9400e1b3 	bl	591b8 <<std::time::Instant>::now>
   20af0:	f81c83a0 	stur	x0, [x29, #-56]
   20af4:	5280002b 	mov	w11, #0x1                   	// #1
   20af8:	b81d03a1 	stur	w1, [x29, #-48]
   20afc:	f9400328 	ldr	x8, [x25]
   20b00:	f81e03bf 	stur	xzr, [x29, #-32]
   20b04:	381dc3ab 	sturb	w11, [x29, #-36]
   20b08:	a9402508 	ldp	x8, x9, [x8]
   20b0c:	a941252a 	ldp	x10, x9, [x9, #16]
   20b10:	d100054a 	sub	x10, x10, #0x1
   20b14:	927ced4a 	and	x10, x10, #0xfffffffffffffff0
   20b18:	8b0a0108 	add	x8, x8, x10
   20b1c:	d10093aa 	sub	x10, x29, #0x24
   20b20:	a93f2bb3 	stp	x19, x10, [x29, #-16]
   20b24:	91004100 	add	x0, x8, #0x10
   20b28:	910103e1 	add	x1, sp, #0x40
   20b2c:	d10043a2 	sub	x2, x29, #0x10
   20b30:	aa1403e3 	mov	x3, x20
   20b34:	d63f0120 	blr	x9
   20b38:	35000680 	cbnz	w0, 20c08 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x31c>
   20b3c:	f85e03a8 	ldur	x8, [x29, #-32]
   20b40:	b4000568 	cbz	x8, 20bec <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x300>
   20b44:	f85e83a8 	ldur	x8, [x29, #-24]
   20b48:	f81f03a8 	stur	x8, [x29, #-16]
   20b4c:	d100e3a0 	sub	x0, x29, #0x38
   20b50:	9400e1ca 	bl	59278 <<std::time::Instant>::elapsed>
   20b54:	f94017f7 	ldr	x23, [sp, #40]
   20b58:	f9400fe8 	ldr	x8, [sp, #24]
   20b5c:	aa0003f6 	mov	x22, x0
   20b60:	2a0103f5 	mov	w21, w1
   20b64:	eb0802ff 	cmp	x23, x8
   20b68:	54fff5e1 	b.ne	20a24 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x138>  // b.any
   20b6c:	910063e0 	add	x0, sp, #0x18
   20b70:	97ffa255 	bl	94c4 <<alloc::raw_vec::RawVec<u64>>::grow_one>
   20b74:	17ffffac 	b	20a24 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x138>
   20b78:	a941d3f3 	ldp	x19, x20, [sp, #24]
   20b7c:	f94017f5 	ldr	x21, [sp, #40]
   20b80:	9100c3e0 	add	x0, sp, #0x30
   20b84:	9400e1bd 	bl	59278 <<std::time::Instant>::elapsed>
   20b88:	52994008 	mov	w8, #0xca00                	// #51712
   20b8c:	f94003ea 	ldr	x10, [sp]
   20b90:	72a77348 	movk	w8, #0x3b9a, lsl #16
   20b94:	9b087c09 	mul	x9, x0, x8
   20b98:	a9005153 	stp	x19, x20, [x10]
   20b9c:	f9000955 	str	x21, [x10, #16]
   20ba0:	9bc87c08 	umulh	x8, x0, x8
   20ba4:	ab214129 	adds	x9, x9, w1, uxtw
   20ba8:	9a883508 	cinc	x8, x8, cs	// cs = hs, nlast
   20bac:	a9022149 	stp	x9, x8, [x10, #32]
   20bb0:	a94d4ff4 	ldp	x20, x19, [sp, #208]
   20bb4:	a94c57f6 	ldp	x22, x21, [sp, #192]
   20bb8:	a94b5ff8 	ldp	x24, x23, [sp, #176]
   20bbc:	a94a67fa 	ldp	x26, x25, [sp, #160]
   20bc0:	a9496ffc 	ldp	x28, x27, [sp, #144]
   20bc4:	a9487bfd 	ldp	x29, x30, [sp, #128]
   20bc8:	910383ff 	add	sp, sp, #0xe0
   20bcc:	d65f03c0 	ret
   20bd0:	d0000340 	adrp	x0, 8a000 <anon.ceb02f5c30958da20bef8c4e23c9d405.3.llvm.4026647849262336420+0x190>
   20bd4:	910d8000 	add	x0, x0, #0x360
   20bd8:	f0000542 	adrp	x2, cb000 <__abi_tag+0x19550>
   20bdc:	9129a042 	add	x2, x2, #0xa68
   20be0:	52800361 	mov	w1, #0x1b                  	// #27
   20be4:	97ffb917 	bl	f040 <core::option::expect_failed>
   20be8:	14000015 	b	20c3c <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x350>
   20bec:	d0000340 	adrp	x0, 8a000 <anon.ceb02f5c30958da20bef8c4e23c9d405.3.llvm.4026647849262336420+0x190>
   20bf0:	910d8000 	add	x0, x0, #0x360
   20bf4:	f0000542 	adrp	x2, cb000 <__abi_tag+0x19550>
   20bf8:	9129a042 	add	x2, x2, #0xa68
   20bfc:	52800361 	mov	w1, #0x1b                  	// #27
   20c00:	97ffb910 	bl	f040 <core::option::expect_failed>
   20c04:	1400000e 	b	20c3c <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x350>
   20c08:	d0000340 	adrp	x0, 8a000 <anon.ceb02f5c30958da20bef8c4e23c9d405.3.llvm.4026647849262336420+0x190>
   20c0c:	91131000 	add	x0, x0, #0x4c4
   20c10:	f0000542 	adrp	x2, cb000 <__abi_tag+0x19550>
   20c14:	913b6042 	add	x2, x2, #0xed8
   20c18:	52800561 	mov	w1, #0x2b                  	// #43
   20c1c:	97ffa096 	bl	8e74 <core::result::unwrap_failed::<nos_platform::data::shared::Poisoned>>
   20c20:	14000007 	b	20c3c <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x350>
   20c24:	52800100 	mov	w0, #0x8                   	// #8
   20c28:	aa1503e1 	mov	x1, x21
   20c2c:	97ffb8c3 	bl	ef38 <alloc::raw_vec::handle_error>
   20c30:	f0000540 	adrp	x0, cb000 <__abi_tag+0x19550>
   20c34:	913bc000 	add	x0, x0, #0xef0
   20c38:	97ffb9cc 	bl	f368 <core::panicking::panic_const::panic_const_rem_by_zero>
   20c3c:	d4200020 	brk	#0x1
   20c40:	b5000133 	cbnz	x19, 20c64 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x378>
   20c44:	1400000e 	b	20c7c <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x390>
   20c48:	14000004 	b	20c58 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x36c>
   20c4c:	14000003 	b	20c58 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x36c>
   20c50:	14000002 	b	20c58 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x36c>
   20c54:	14000001 	b	20c58 <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x36c>
   20c58:	f9400ff3 	ldr	x19, [sp, #24]
   20c5c:	b4000113 	cbz	x19, 20c7c <std::sys::backtrace::__rust_begin_short_backtrace::<t19_public::measure::read_load<u64, t19_public::run<u64>::{closure#1}>::{closure#0}::{closure#0}, (alloc::vec::Vec<u64>, u128)>+0x390>
   20c60:	f94013f4 	ldr	x20, [sp, #32]
   20c64:	d37df261 	lsl	x1, x19, #3
   20c68:	aa0003f3 	mov	x19, x0
   20c6c:	aa1403e0 	mov	x0, x20
   20c70:	52800102 	mov	w2, #0x8                   	// #8
   20c74:	94002df5 	bl	2c448 <__rustc::__rust_dealloc>
   20c78:	aa1303e0 	mov	x0, x19
   20c7c:	97ff9961 	bl	7200 <_Unwind_Resume@plt>

