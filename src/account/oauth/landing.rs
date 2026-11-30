const TEMPLATE: &str = include_str!("landing.html");

/// The page the browser lands on back from the consent page. Every value
/// filled in is fixed text: nothing from the redirect reaches the HTML.
pub fn page(signed_in: bool) -> String {
    let (tone, postmark, title, detail) = if signed_in {
        (
            "ok",
            "SIGNED IN",
            "You're signed in",
            "You can close this window and return to the terminal.",
        )
    } else {
        (
            "err",
            "NOT DELIVERED",
            "Sign-in did not go through",
            "Return to the terminal to see why and try again.",
        )
    };

    TEMPLATE
        .replace("{{tone}}", tone)
        .replace("{{postmark}}", postmark)
        .replace("{{title}}", title)
        .replace("{{detail}}", detail)
}
