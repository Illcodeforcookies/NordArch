pub(super) struct StripCtx<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) out: &'a mut Vec<u8>,
    pub(super) i: usize,
    pub(super) strip_comments: bool,
    pub(super) strip_strings: bool,
}

impl<'a> StripCtx<'a> {
    #[inline]
    pub(super) fn peek(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.i + offset).copied()
    }

    #[inline]
    pub(super) fn push_byte(&mut self, b: u8, mask: bool) {
        if mask && b != b'\n' {
            self.out.push(b' ');
        } else {
            self.out.push(b);
        }
        self.i += 1;
    }

    pub(super) fn strip_line_comment(&mut self, prefix_len: usize) {
        let mask = self.strip_comments;
        for _ in 0..prefix_len {
            self.push_byte(self.bytes[self.i], mask);
        }
        while let Some(b) = self.peek(0) {
            if b == b'\n' {
                break;
            }
            self.push_byte(b, mask);
        }
    }

    pub(super) fn strip_block_comment(&mut self, nested: bool) {
        let mask = self.strip_comments;
        self.push_byte(self.bytes[self.i], mask);
        self.push_byte(self.bytes[self.i], mask);
        let mut depth = 1usize;
        while let Some(b) = self.peek(0) {
            if nested && b == b'/' && self.peek(1) == Some(b'*') {
                depth += 1;
                self.push_byte(b'/', mask);
                self.push_byte(b'*', mask);
                continue;
            }
            if b == b'*' && self.peek(1) == Some(b'/') {
                self.push_byte(b'*', mask);
                self.push_byte(b'/', mask);
                depth -= 1;
                if depth == 0 {
                    break;
                }
                continue;
            }
            self.push_byte(b, mask);
        }
    }

    pub(super) fn strip_quoted_string(&mut self, quote: u8, multiline: bool) {
        let mask = self.strip_strings;
        self.push_byte(quote, mask);
        while let Some(b) = self.peek(0) {
            if b == b'\\' && self.peek(1).is_some() {
                self.push_byte(b, mask);
                let next = self.bytes[self.i];
                self.push_byte(next, mask);
                continue;
            }
            if b == quote {
                self.push_byte(b, mask);
                break;
            }
            if !multiline && b == b'\n' {
                break;
            }
            self.push_byte(b, mask);
        }
    }

    pub(super) fn prev_is_ident(&self) -> bool {
        self.i > 0 && is_ident_byte(self.bytes[self.i - 1])
    }
}

pub(super) fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}
