//! An HTTP answer, as much of it as a local engine's needs: a status, and a
//! body by its length, in chunks, or up to the end.

/// Ends the head.
const BREAK: &[u8] = b"\r\n\r\n";

#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// All of it is there: the status and the body.
    Whole(u16, Vec<u8>),
    /// More is to come.
    More,
    /// Not an answer.
    Wrong,
}

fn find(bytes: &[u8], what: &[u8]) -> Option<usize> {
    bytes.windows(what.len()).position(|part| part == what)
}

/// What has come so far; `ended` once nothing more will.
pub fn parse(bytes: &[u8], ended: bool) -> Answer {
    let Some(end) = find(bytes, BREAK) else {
        return if ended { Answer::Wrong } else { Answer::More };
    };
    let (head, rest) = bytes.split_at(end);
    let body = rest.get(BREAK.len()..).unwrap_or_default();
    let head = String::from_utf8_lossy(head).to_lowercase();
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .filter(|line| line.starts_with("http/1."))
        .and_then(|line| line.split(' ').nth(1)?.parse().ok());
    let Some(status) = status else {
        return Answer::Wrong;
    };
    let header = |name: &str| {
        head.split("\r\n")
            .filter_map(|line| line.split_once(':'))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.trim())
    };
    if header("transfer-encoding").is_some_and(|value| value.contains("chunked")) {
        return match chunks(body) {
            Ok(Some(body)) => Answer::Whole(status, body),
            Ok(None) if !ended => Answer::More,
            _ => Answer::Wrong,
        };
    }
    let Some(length) = header("content-length") else {
        return if ended {
            Answer::Whole(status, body.to_vec())
        } else {
            Answer::More
        };
    };
    let Ok(length) = length.parse::<usize>() else {
        return Answer::Wrong;
    };
    match body.get(..length) {
        Some(body) => Answer::Whole(status, body.to_vec()),
        None if ended => Answer::Wrong,
        None => Answer::More,
    }
}

/// The chunks put together; none while the last one isn't there.
fn chunks(mut body: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    let mut out = Vec::new();
    loop {
        let Some(line) = find(body, b"\r\n") else {
            return Ok(None);
        };
        let size = body.get(..line).unwrap_or_default();
        // What follows a `;` is nobody's business.
        let size = String::from_utf8_lossy(size);
        let size = size.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size, 16).map_err(|_| ())?;
        if size == 0 {
            return Ok(Some(out));
        }
        let from = line + 2;
        let to = from.checked_add(size).ok_or(())?;
        let (Some(chunk), Some(rest)) = (body.get(from..to), body.get(to + 2..)) else {
            return Ok(None);
        };
        out.extend_from_slice(chunk);
        body = rest;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every start of an answer asks for more; all of it is the body.
    fn whole(answer: &str, status: u16, body: &str) {
        let bytes = answer.as_bytes();
        for cut in 0..bytes.len() {
            let start = bytes.get(..cut).unwrap_or_default();
            assert_eq!(parse(start, false), Answer::More, "{cut}");
        }
        assert_eq!(parse(bytes, false), Answer::Whole(status, body.into()));
    }

    #[test]
    fn a_body_by_its_length() {
        whole(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n[]",
            200,
            "[]",
        );
    }

    #[test]
    fn a_body_in_chunks() {
        let start = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\n[{\"a\"\r\nA;x=1\r\n:\"bcdefgh\"\r\n2\r\n}]\r\n0\r\n";
        whole(start, 200, "[{\"a\":\"bcdefgh\"}]");
    }

    #[test]
    fn a_body_up_to_the_end() {
        let answer = b"HTTP/1.0 404 Not Found\r\n\r\nno";
        assert_eq!(parse(answer, false), Answer::More);
        assert_eq!(parse(answer, true), Answer::Whole(404, b"no".to_vec()));
    }

    #[test]
    fn what_is_not_an_answer() {
        assert_eq!(parse(b"SSH-2.0\r\n\r\n", true), Answer::Wrong);
        assert_eq!(parse(b"HTTP/1.1 200 OK\r\n", true), Answer::Wrong);
        let cut = b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\n[]";
        assert_eq!(parse(cut, true), Answer::Wrong);
        let odd = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n";
        assert_eq!(parse(odd, false), Answer::Wrong);
    }
}
