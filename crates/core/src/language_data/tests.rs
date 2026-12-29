use std::fs;
use std::io::Write as _;
use std::sync::Arc;

use flate2::Compression;
use flate2::write::GzEncoder;
use tempfile::TempDir;
use wiremock::matchers::path;
use wiremock::{Mock, MockServer, ResponseTemplate};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::{Study, StudyError, Vocabulary, WordList};

const CEDICT_TEXT: &str = "# CC-CEDICT\n貓 猫 [mao1] /cat/CL:隻|只[zhi1]/\n";
const JIEBA_TEXT: &str = "小猫 10 n\n";
const UNIHAN_TEXT: &str = "# Unihan\n#\tkHanyuPinlu\n\
    U+732B\tkHanyuPinlu\tmāo(107)\n\
    U+732B\tkMandarin\tmāo\n\
    U+732B\tkTGHZ2013\t239.010:māo\n";
const UNIHAN_KEPT: &str = "U+732B\tkHanyuPinlu\tmāo(107)\nU+732B\tkTGHZ2013\t239.010:māo\n";

fn gzip(text: &str) -> Vec<u8> {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
    gzip.write_all(text.as_bytes()).unwrap();
    gzip.finish().unwrap()
}

fn unihan_zip() -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in [
        (
            "Unihan_Variants.txt",
            "U+732B\tkTraditionalVariant\tU+8C93\n",
        ),
        ("Unihan_Readings.txt", UNIHAN_TEXT),
    ] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The three downloads, in the order they are made.
fn downloads() -> [(&'static str, Vec<u8>); 3] {
    [
        ("/cedict", gzip(CEDICT_TEXT)),
        ("/unihan", unihan_zip()),
        ("/jieba", JIEBA_TEXT.into()),
    ]
}

fn data(folder: &TempDir, server: &MockServer) -> LanguageData {
    let [cedict, unihan, jieba] = downloads();
    let source = |file, (path, bytes): (&str, Vec<u8>), format, fixed: bool| Source {
        file,
        url: format!("{}{path}", server.uri()),
        format,
        sha256: fixed.then(|| sha256(&bytes)),
    };
    LanguageData::with(
        folder.path().join("language"),
        vec![
            source("cedict.txt", cedict, Format::Gzip, false),
            source("unihan-readings.txt", unihan, Format::Unihan, true),
            source("jieba-frequencies.txt", jieba, Format::Plain, true),
        ],
    )
}

async fn serve(server: &MockServer, at: &str, response: ResponseTemplate) {
    Mock::given(path(at))
        .respond_with(response)
        .mount(server)
        .await;
}

async fn serve_all(server: &MockServer) {
    for (at, bytes) in downloads() {
        serve(server, at, ResponseTemplate::new(200).set_body_bytes(bytes)).await;
    }
}

async fn requests(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

fn files(folder: &TempDir) -> Vec<String> {
    let Ok(files) = fs::read_dir(folder.path().join("language")) else {
        return Vec::new();
    };
    let mut names: Vec<_> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn is_failed(state: &DataState) -> bool {
    matches!(state, DataState::Failed { .. })
}

#[tokio::test]
async fn downloads_once_and_keeps_what_is_needed() {
    let (folder, server) = (TempDir::new().unwrap(), MockServer::start().await);
    serve_all(&server).await;

    let first = data(&folder, &server);
    assert_eq!(first.state(), DataState::Missing);
    assert_eq!(first.download().await, DataState::Ready);

    let read = |name| fs::read_to_string(folder.path().join("language").join(name)).unwrap();
    assert_eq!(read("cedict.txt"), CEDICT_TEXT);
    assert_eq!(read("unihan-readings.txt"), UNIHAN_KEPT);
    assert_eq!(read("jieba-frequencies.txt"), JIEBA_TEXT);

    let restarted = data(&folder, &server);
    assert_eq!(restarted.state(), DataState::Ready);
    assert_eq!(restarted.download().await, DataState::Ready);
    assert_eq!(requests(&server).await, 3);
}

#[tokio::test]
async fn asking_twice_at_once_downloads_once() {
    let (folder, server) = (TempDir::new().unwrap(), MockServer::start().await);
    serve_all(&server).await;
    let data = data(&folder, &server);

    let (a, b) = tokio::join!(data.download(), data.download());

    assert_eq!((a, b), (DataState::Ready, DataState::Ready));
    assert_eq!(requests(&server).await, 3);
}

#[tokio::test]
async fn both_who_asked_hear_of_one_failure() {
    let (folder, server) = (TempDir::new().unwrap(), MockServer::start().await);
    serve(&server, "/cedict", ResponseTemplate::new(500)).await;
    serve_all(&server).await;
    let data = data(&folder, &server);

    let (a, b) = tokio::join!(data.download(), data.download());

    assert!(is_failed(&a) && a == b, "{a:?} {b:?}");
    assert_eq!(requests(&server).await, 3);
}

#[tokio::test]
async fn one_failure_leaves_only_that_file_for_the_retry() {
    let (folder, server) = (TempDir::new().unwrap(), MockServer::start().await);
    Mock::given(path("/cedict"))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    serve_all(&server).await;
    let data = data(&folder, &server);

    let failed = data.download().await;
    assert!(is_failed(&failed), "{failed:?}");
    assert_eq!(data.state(), failed);
    assert_eq!(
        files(&folder),
        ["jieba-frequencies.txt", "unihan-readings.txt"]
    );

    assert_eq!(data.download().await, DataState::Ready);
    assert_eq!(requests(&server).await, 4);
}

#[tokio::test]
async fn study_mode_recovers_from_a_failure_and_then_keeps_the_data() {
    let (folder, server) = (TempDir::new().unwrap(), MockServer::start().await);
    Mock::given(path("/cedict"))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    serve_all(&server).await;
    let study = Study::new(
        Arc::new(data(&folder, &server)),
        Arc::new(Vocabulary::new(folder.path().join("words.sqlite"))),
    );

    assert!(matches!(study.prepare().await, Err(StudyError::Data(_))));
    study.prepare().await.unwrap();

    fs::remove_dir_all(folder.path().join("language")).unwrap();
    assert!(study.split("猫").await.unwrap()[0].word);
    let explanation = study.explain("猫").await.unwrap();
    assert_eq!(explanation.entries[0].pinyin, "māo");
}

#[tokio::test]
async fn damaged_downloads_are_not_kept() {
    let [cedict, unihan, jieba] = downloads();
    let half = |bytes: &[u8]| bytes[..bytes.len() / 2].to_vec();
    let cases = [
        (cedict.0, half(&cedict.1)),
        (cedict.0, b"<html>Not found</html>".to_vec()),
        (cedict.0, gzip("# CC-CEDICT\n")),
        (unihan.0, half(&unihan.1)),
        (jieba.0, half(&jieba.1)),
    ];
    for (at, damaged) in cases {
        let (folder, server) = (TempDir::new().unwrap(), MockServer::start().await);
        serve(
            &server,
            at,
            ResponseTemplate::new(200).set_body_bytes(damaged),
        )
        .await;
        serve_all(&server).await;

        let state = data(&folder, &server).download().await;

        let DataState::Failed { message } = state else {
            panic!("{at}: {state:?}");
        };
        assert!(message.contains("damaged"), "{message}");
        let kept = files(&folder);
        assert!(!kept.iter().any(|name| name.contains(&at[1..])), "{kept:?}");
        // No leftovers either.
        assert!(kept.iter().all(|name| name.ends_with(".txt")), "{kept:?}");
    }
}

#[tokio::test]
async fn a_connection_lost_midway_leaves_nothing() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let _ = stream.read(&mut [0; 1024]).await;
        let start = "HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n小猫 10 n\n";
        stream.write_all(start.as_bytes()).await.unwrap();
    });
    let folder = TempDir::new().unwrap();
    // Without a checksum, to see that the length alone is enough.
    let source = Source {
        file: "jieba-frequencies.txt",
        url,
        format: Format::Plain,
        sha256: None,
    };
    let data = LanguageData::with(folder.path().join("language"), vec![source]);

    assert!(is_failed(&data.download().await));
    assert!(files(&folder).is_empty());
}

#[tokio::test]
async fn no_connection_is_an_ordinary_failure() {
    let folder = TempDir::new().unwrap();
    let source = Source {
        file: "cedict.txt",
        // Nothing listens on this port.
        url: "http://127.0.0.1:1/".into(),
        format: Format::Gzip,
        sha256: None,
    };
    let state = LanguageData::with(folder.path().into(), vec![source])
        .download()
        .await;
    let DataState::Failed { message } = state else {
        panic!("{state:?}");
    };
    assert!(message.contains("internet connection"), "{message}");
}

#[tokio::test]
async fn no_word_list_is_added_without_the_dictionary() {
    let (folder, server) = (TempDir::new().unwrap(), MockServer::start().await);
    serve(&server, "/cedict", ResponseTemplate::new(500)).await;
    let vocabulary = Vocabulary::new(folder.path().join("words.sqlite"));
    let study = Study::new(
        Arc::new(data(&folder, &server)),
        Arc::new(Vocabulary::new(folder.path().join("words.sqlite"))),
    );
    let list = WordList::find("hsk-2.0", 1).unwrap();

    let preview = study.preview(list).await.map(|_| ());
    let added = study.add_list(list, chrono::Utc::now()).await.map(|_| ());

    for result in [preview, added] {
        let Err(StudyError::Data(message)) = result else {
            panic!("{result:?}");
        };
        assert!(message.contains("language data"), "{message}");
    }
    assert!(vocabulary.words().unwrap().is_empty());
    assert!(vocabulary.backups().unwrap().is_empty());
}

#[tokio::test]
async fn splits_and_looks_up_once_downloaded() {
    let (folder, server) = (TempDir::new().unwrap(), MockServer::start().await);
    serve_all(&server).await;
    let data = data(&folder, &server);
    assert!(data.splitter().is_err());
    assert!(data.dictionary().is_err());

    data.download().await;

    assert_eq!(data.splitter().unwrap().split("猫猫").len(), 2);
    let dictionary = data.dictionary().unwrap();
    assert!(matches!(dictionary.look_up("猫"), crate::Lookup::Found(_)));
}
