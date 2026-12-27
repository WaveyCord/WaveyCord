//! Answers requests in place of who they were for. Discord makes them as ever, but to a
//! server in this very process, so an answer goes the way of every other.
use std::{
    collections::{HashMap, VecDeque},
    hash::{BuildHasher, RandomState},
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{LazyLock, Mutex, PoisonError},
    thread,
    time::Duration,
};

/// What a request is answered with.
#[derive(Clone)]
pub struct Answer {
    pub status: u16,
    /// Its `Content-Type`.
    pub kind: String,
    pub body: Vec<u8>,
}

/// The start of the address of every answer. Only this process knows it: other programs
/// may reach the server, but get nothing from it.
static SERVER: LazyLock<Option<String>> = LazyLock::new(|| {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    let port = listener.local_addr().ok()?.port();
    let secret = [(); 2].map(|()| RandomState::new().hash_one(port));
    let secret = format!("{:016x}{:016x}", secret[0], secret[1]);
    let path = format!("/{secret}/");
    let start = format!("http://127.0.0.1:{port}{path}");
    let serve = move || {
        for stream in listener.incoming().flatten() {
            let path = path.clone();
            let _ = thread::Builder::new().spawn(move || serve(stream, &path));
        }
    };
    let thread = thread::Builder::new().name("waveycord-answers".into());
    thread.spawn(serve).ok().map(|_| start)
});

/// The latest answers, each with the address that was asked for.
#[derive(Default)]
struct Answers {
    count: u64,
    order: VecDeque<u64>,
    by_number: HashMap<u64, (String, Answer)>,
}

static ANSWERS: LazyLock<Mutex<Answers>> = LazyLock::new(Mutex::default);

/// Where a request to `url` gets `answer`.
pub(super) fn address(url: &str, answer: Answer) -> Option<String> {
    /// Discord may ask again after a failure, but not for one that long ago.
    const MOST: usize = 256;
    let start = SERVER.as_ref()?;
    let mut answers = ANSWERS.lock().unwrap_or_else(PoisonError::into_inner);
    answers.count += 1;
    let number = answers.count;
    answers.by_number.insert(number, (url.to_owned(), answer));
    answers.order.push_back(number);
    if answers.order.len() > MOST
        && let Some(oldest) = answers.order.pop_front()
    {
        answers.by_number.remove(&oldest);
    }
    Some(format!("{start}{number}"))
}

/// The address that was asked for, if `url` is that of an answer.
pub fn asked(url: &str) -> Option<String> {
    let number = url.strip_prefix(SERVER.as_ref()?.as_str())?.parse().ok()?;
    let answers = ANSWERS.lock().unwrap_or_else(PoisonError::into_inner);
    answers.by_number.get(&number).map(|(url, _)| url.clone())
}

fn serve(mut stream: TcpStream, path: &str) {
    let patience = Some(Duration::from_secs(5));
    let _ = stream.set_read_timeout(patience);
    let _ = stream.set_write_timeout(patience);
    let Ok(asked) = read(&mut stream) else {
        return;
    };
    let number = asked.strip_prefix(path).and_then(|it| it.parse().ok());
    let answers = ANSWERS.lock().unwrap_or_else(PoisonError::into_inner);
    let answer = number.and_then(|number: u64| answers.by_number.get(&number).cloned());
    drop(answers);
    if let Some((_, answer)) = answer {
        let _ = stream.write_all(&written(&answer));
    }
}

/// The path that is asked for, once the whole request came in.
fn read(stream: &mut impl Read) -> io::Result<String> {
    const MOST_HEADERS: usize = 1 << 16;
    let mut got = Vec::new();
    let mut part = [0; 4096];
    let head = loop {
        if let Some(at) = got.windows(4).position(|four| four == b"\r\n\r\n") {
            break at;
        }
        let count = stream.read(&mut part)?;
        if count == 0 || got.len() > MOST_HEADERS {
            return Err(io::ErrorKind::InvalidData.into());
        }
        got.extend_from_slice(&part[..count]);
    };
    let text = String::from_utf8_lossy(&got[..head]).into_owned();
    let length = text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        let ours = name.eq_ignore_ascii_case("content-length");
        ours.then(|| value.trim().parse::<usize>().ok())?
    });
    // Discord would take it for a broken connection if its body were not read.
    let mut left = length.unwrap_or(0).saturating_sub(got.len() - head - 4);
    while left > 0 {
        let count = stream.read(&mut part)?;
        if count == 0 {
            break;
        }
        left = left.saturating_sub(count);
    }
    let path = text.split(' ').nth(1).unwrap_or_default();
    Ok(path.to_owned())
}

fn written(answer: &Answer) -> Vec<u8> {
    // One line, or it would start another header.
    let kind = answer.kind.replace(['\r', '\n'], " ");
    let mut head = format!("HTTP/1.1 {} Overridden\r\n", answer.status);
    // These have no body, and may not tell of one.
    let bare = matches!(answer.status, 100..=199 | 204 | 304);
    if !bare {
        let length = answer.body.len();
        head += &format!("Content-Type: {kind}\r\nContent-Length: {length}\r\n");
    }
    head += "Connection: close\r\n\r\n";
    let mut all = head.into_bytes();
    if !bare {
        all.extend_from_slice(&answer.body);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(address: &str, body: &str) -> String {
        let rest = address.strip_prefix("http://").unwrap();
        let (host, path) = rest.split_at(rest.find('/').unwrap());
        let mut stream = TcpStream::connect(host).unwrap();
        let length = body.len();
        let request = format!("POST {path} HTTP/1.1\r\ncontent-length: {length}\r\n\r\n{body}");
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    #[test]
    fn answers_only_who_knows_the_address() {
        let answer = Answer {
            status: 418,
            kind: "text/plain\r\nX: y".into(),
            body: b"tea".into(),
        };
        let at = address("https://discord.com/api/v9/a", answer).unwrap();
        assert_eq!(asked(&at).unwrap(), "https://discord.com/api/v9/a");
        assert_eq!(asked("https://discord.com/api/v9/a"), None);
        let got = ask(&at, &"x".repeat(10_000));
        assert!(got.starts_with("HTTP/1.1 418 "), "{got}");
        assert!(got.ends_with("\r\n\r\ntea") && !got.contains("\r\nX:"));
        let (host, _) = at[7..].split_once('/').unwrap();
        assert_eq!(ask(&format!("http://{host}/1"), ""), "");
    }
}
