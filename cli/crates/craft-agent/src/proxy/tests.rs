use super::reply;

mod assistant;
mod boundary;
mod comment;
mod foreign;
mod framing;
mod script;
mod suffix;

fn clean(text: &str) -> String {
    reply(text).expect("a document")
}
