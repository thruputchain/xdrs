//! Tests the methods of the `UncheckedBufWriter`s.

mod cxs {
    use core::mem::MaybeUninit;
    use xdrs::cxs::unchecked_buf_writer::UncheckedBufWriter;
    use xdrs::{WriteXDR, WriterUnchecked};

    // Writes `v` with both the checked and unchecked CXS writers and
    // asserts identical output.
    fn check<T: WriteXDR>(v: &T, write_unchecked: impl FnOnce(&mut UncheckedBufWriter<'_>)) {
        let mut cbuf = [MaybeUninit::uninit(); 64];
        let clen = xdrs::cxs::encode_into(v, &mut cbuf).unwrap();

        let mut ubuf = [MaybeUninit::uninit(); 64];
        let mut w = UncheckedBufWriter::new(&mut ubuf);
        write_unchecked(&mut w);
        let ulen = w.written();

        assert_eq!(clen, ulen);
        // SAFETY: both writers initialized their first `len` bytes.
        let (c, u) = unsafe {
            (
                cbuf[..clen].assume_init_ref(),
                ubuf[..ulen].assume_init_ref(),
            )
        };
        assert_eq!(c, u);
    }

    #[test]
    fn u32_all_widths() {
        // Header-byte, 1-, 2-, and 4-byte representations.
        for n in [0u32, 62, 63, 255, 256, 65535, 65536, u32::MAX] {
            // SAFETY: the 64-byte buffer covers the worst-case size (5).
            check(&n, |w| unsafe { w.write_u32(n) });
        }
    }

    #[test]
    fn i32_all_widths() {
        for n in [
            0i32,
            31,
            -31,
            32,
            -32,
            127,
            -128,
            128,
            -129,
            i32::MAX,
            i32::MIN,
        ] {
            // SAFETY: the 64-byte buffer covers the worst-case size (5).
            check(&n, |w| unsafe { w.write_i32(n) });
        }
    }

    #[test]
    fn i64_u64_and_16bit() {
        for n in [0i64, i32::MAX as i64, i32::MAX as i64 + 1, i64::MIN] {
            // SAFETY: the 64-byte buffer covers the worst-case size (9).
            check(&n, |w| unsafe { w.write_i64(n) });
        }
        for n in [0u64, u32::MAX as u64, u32::MAX as u64 + 1, u64::MAX] {
            // SAFETY: the 64-byte buffer covers the worst-case size (9).
            check(&n, |w| unsafe { w.write_u64(n) });
        }
        for n in [0u16, 62, 63, 255, 256, u16::MAX] {
            // SAFETY: the 64-byte buffer covers the worst-case size (3).
            check(&n, |w| unsafe { w.write_u16(n) });
        }
        for n in [0i16, 31, -31, 32, i16::MAX, i16::MIN] {
            // SAFETY: the 64-byte buffer covers the worst-case size (3).
            check(&n, |w| unsafe { w.write_i16(n) });
        }
    }

    #[test]
    fn bool_floats_opaque() {
        // SAFETY (each): the 64-byte buffer covers the worst-case size.
        let flag = true;
        check(&flag, |w| unsafe { w.write_bool(flag) });
        let single = 1.5f32;
        check(&single, |w| unsafe { w.write_f32(single) });
        let double = 1.5f64;
        check(&double, |w| unsafe { w.write_f64(double) });
        let bytes: &[u8] = b"hello";
        check(&bytes, |w| unsafe { w.write_opaque_variable(bytes) });
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "UncheckedBufWriter: buffer overflow")]
    fn overflow_debug_asserts() {
        let mut buf: [MaybeUninit<u8>; 0] = [];
        let mut w = UncheckedBufWriter::new(&mut buf);
        // Deliberate contract violation: caught by the debug_assert before
        // any out-of-bounds write happens.
        unsafe { w.write_u32(1) };
    }
}

mod txs {
    use core::mem::MaybeUninit;
    use xdrs::WriterUnchecked;
    use xdrs::txs::unchecked_buf_writer::UncheckedBufWriter;

    #[test]
    fn ints_and_bool() {
        let mut buf = [MaybeUninit::uninit(); 8];
        let mut w = UncheckedBufWriter::new(&mut buf);
        // SAFETY: 4 + 4 bytes fit in the 8-byte buffer.
        unsafe {
            w.write_u32(42);
            w.write_bool(true);
        }
        let written = w.written();
        assert_eq!(written, 8);
        // SAFETY: the first `written` bytes were just initialized.
        let bytes = unsafe { buf[..written].assume_init_ref() };
        assert_eq!(bytes, [0, 0, 0, 42, 0, 0, 0, 1]);
    }

    #[test]
    fn opaque_variable_pads() {
        let mut buf = [MaybeUninit::uninit(); 8];
        let mut w = UncheckedBufWriter::new(&mut buf);
        // SAFETY: 4-byte length prefix + 2 data bytes + 2 pad bytes fit exactly.
        unsafe { w.write_opaque_variable(b"hi") };
        let written = w.written();
        assert_eq!(written, 8);
        // SAFETY: the first `written` bytes were just initialized.
        let bytes = unsafe { buf[..written].assume_init_ref() };
        assert_eq!(bytes, [0, 0, 0, 2, 0x68, 0x69, 0, 0]);
    }

    #[test]
    fn opaque_fixed_pads() {
        let mut buf = [MaybeUninit::uninit(); 4];
        let mut w = UncheckedBufWriter::new(&mut buf);
        // SAFETY: 3 data bytes + 1 pad byte fit exactly.
        unsafe { w.write_opaque_fixed(&[0xAA, 0xBB, 0xCC]) };
        let written = w.written();
        assert_eq!(written, 4);
        // SAFETY: the first `written` bytes were just initialized.
        let bytes = unsafe { buf[..written].assume_init_ref() };
        assert_eq!(bytes, [0xAA, 0xBB, 0xCC, 0x00]);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "UncheckedBufWriter: buffer overflow")]
    fn overflow_debug_asserts() {
        let mut buf = [MaybeUninit::uninit(); 3];
        let mut w = UncheckedBufWriter::new(&mut buf);
        // Deliberate contract violation: caught by the debug_assert before
        // any out-of-bounds write happens.
        unsafe { w.write_u32(1) };
    }
}
