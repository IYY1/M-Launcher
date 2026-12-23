//! يتأكد إن الاتصال الحقيقي بـ Twitch يشتغل، بمفاتيح وهمية: المتوقع رسالة «المفاتيح مو صحيحة».
//! لو طلع «ما قدرت أوصل للإنترنت» فالمشكلة في الشبكة أو TLS مو في المفاتيح.
//! `cargo run -p mesh-launcher-core --example igdb_check`

use mesh_launcher_core::igdb::{Client, Credentials, Net};

fn main() {
    let fake = Credentials {
        client_id: "not-a-real-id".into(),
        client_secret: "not-a-real-secret".into(),
    };
    match Client::connect(&Net, &fake) {
        Ok(_) => println!("UNEXPECTED: fake keys were accepted"),
        Err(message) => println!("{message}"),
    }
}
