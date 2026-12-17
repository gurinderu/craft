use super::reply;

mod boundary;
mod foreign;
mod framing;
mod script;
mod suffix;

fn clean(text: &str) -> String {
    reply(text).expect("a document")
}
