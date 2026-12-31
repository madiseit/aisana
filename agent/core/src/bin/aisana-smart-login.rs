//! T80.0: the owner signs in with ChatGPT once, for the sample of the smart mode. Opens the browser, keeps the sign-in in
//! the Credential Manager and asks one short question to show that the plan answers. `out` signs out.

use std::time::Instant;

use aisana_core::smart::chatgpt;
use aisana_core::smart::run::{Model, Turn};

#[tokio::main]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("out") {
        chatgpt::sign_out(chatgpt::RECORD);
        println!("Signed out on this PC.");
        return;
    }
    if chatgpt::stored(chatgpt::RECORD).is_none() || std::env::args().nth(1).as_deref() == Some("again") {
        let signed = chatgpt::sign_in(chatgpt::RECORD, |url| {
            println!("The browser opens. If it does not, open this page:\n{url}\n");
            aisana_core::actions::process::open_url(url)
        })
        .await;
        if let Err(why) = signed {
            println!("The sign-in did not work. The exact answer:\n{why}");
            std::process::exit(1);
        }
        println!("Signed in.");
    }
    let model = chatgpt::ChatGpt::new(chatgpt::RECORD);
    match model.models().await {
        Ok(list) => println!("Models of the plan: {}", list.join(", ")),
        Err(why) => println!("The list of models did not come: {why:?}"),
    }
    for attempt in 1..=2 {
        let (out, mut coming) = tokio::sync::mpsc::unbounded_channel();
        let began = Instant::now();
        let turns = vec![Turn { user: true, text: "Request: what is 2+2?\nThe window cannot be read.".into(), picture: None }];
        let answer = tokio::spawn(model.clone().ask(turns, out));
        let (mut text, mut first) = (String::new(), None);
        while let Some(piece) = coming.recv().await {
            first.get_or_insert_with(|| began.elapsed().as_millis());
            text.push_str(&piece);
        }
        match answer.await {
            Ok(Ok(())) => println!("Question {attempt}: first words after {} ms, all after {} ms: {text}", first.unwrap_or_default(), began.elapsed().as_millis()),
            other => {
                println!("The request did not work. The exact answer:\n{other:?}");
                std::process::exit(1);
            }
        }
    }
}
