//! Images in the rendered View of HTML mail: never fetched, each one gone
//! or shown as a label.

use crate::support;

use std::net::TcpListener;

use support::rendered::{DEFAULT, at, frames, html, page, pane, preview};

// A remote image is a tracking risk: nothing is fetched. One with nothing to
// say takes no room, so a banner leaves no blank rows behind.
#[test]
fn images_are_never_fetched_and_one_without_alt_takes_no_room() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let body = html(&format!(
        "<p>Above</p><img src=\"http://127.0.0.1:{port}/banner.png\" width=\"600\" \
         height=\"300\"><p>Below</p><img src=\"http://127.0.0.1:{port}/logo.png\" alt=\"Acme\">\
         <p>End</p>"
    ));
    let screen = preview(body, &DEFAULT, "Acme");
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    // One blank row: the margins of the two paragraphs.
    assert_eq!(row("Below") - row("Above"), 2, "{}", rows.join("\n"));
    assert!(listener.accept().is_err(), "an image was fetched");
}

// An alt is one row, however tall the image. A name shows whole, as cut
// to the image's width it named nothing; a longer alt is cut.
#[test]
fn an_alt_is_one_row_and_a_name_shows_whole() {
    let image = |alt: &str| {
        format!("<img src=\"https://cdn.example/b.png\" width=\"80\" height=\"96\" alt=\"{alt}\">")
    };

    let body = html(&format!(
        "<p>Above</p>{}<p>Below</p>{}<p>End</p>",
        image("Spring collection banner"),
        image("Extraordinarily comprehensive springtime collection")
    ));
    let screen = preview(body, &DEFAULT, "Spring");
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    assert_eq!(row("Below") - row("Above"), 4, "{}", rows.join("\n"));
    assert_eq!(rows[row("Spring")].trim(), "Spring collection");
    // 32 columns, the most a label grows to.
    assert_eq!(
        rows[row("Extraordinarily")].trim(),
        "Extraordinarily comprehensive s…"
    );
}

// Mail reuses one image file with a different alt each time; each keeps
// its own.
#[test]
fn images_from_one_file_keep_their_own_alts() {
    let body = page("images-from-one-file-keep-their-own-alts");
    let screen = preview(body, &DEFAULT, "Second card");
    assert!(screen.contains("First card"), "{}", screen.text());
}

// Icons and alts that repeat their row's text are what doubled words in a
// CI report's table: `macOS macOS`, a cut `an` beside each count.
#[test]
fn an_icon_or_an_alt_beside_the_same_text_is_dropped() {
    let body = page("an-icon-or-an-alt-beside-the-same-text-is-dropped");
    let screen = preview(body, &DEFAULT, "product manager");
    let rows = pane(&screen);
    let row = rows.iter().find(|r| r.contains("CI / macOS")).unwrap();
    assert_eq!(
        row.split_whitespace().collect::<Vec<_>>(),
        ["CI", "/", "macOS", "3"]
    );
    let names = rows.iter().filter(|r| r.contains("Jane Doe")).count();
    assert_eq!(names, 1, "{}", rows.join("\n"));
}

// An icon that is all its link shows is named by its alt, which cut names
// nothing; where its box is too narrow, it is cut to fit there.
#[test]
fn a_linked_icon_shows_its_whole_alt_where_it_fits() {
    let icon = "<a href=\"https://social.example\"><img src=\"https://cdn.example/i.png\" \
                width=\"24\" height=\"24\" alt=\"Instagram\"></a>";
    let body = html(&format!(
        "<p>Above</p><div style=\"width:40px\">{icon}<br>Ab</div><p>Free</p>{icon}<p>End</p>"
    ));
    let screen = preview(body, &DEFAULT, "Free");
    let rows = pane(&screen);
    let named: Vec<_> = rows.iter().filter(|r| r.contains("Ins")).collect();
    assert_eq!(named.len(), 2, "{}", rows.join("\n"));
    assert!(
        named[0].contains('…') && !named[0].contains("Instagram"),
        "{}",
        rows.join("\n")
    );
    assert!(named[1].contains("Instagram"));
}

// A picture named by its file, or by whom it shows beside their name, and
// a picture link to `#` name nothing: `github_original_white`, `[link]`.
#[test]
fn a_picture_that_names_nothing_shows_no_label() {
    let image = |size: u8, alt: &str| {
        format!(
            "<img src=\"https://cdn.example/i.png\" width=\"{size}\" height=\"{size}\" alt=\"{alt}\">"
        )
    };

    let body = html(&format!(
        "<p>Above</p>{}<a href=\"#\">{}</a>\
         <table><tr><td>{}</td><td>Ann Lee<br>Engineer</td></tr></table>\
         <a href=\"https://social.example\">{}</a><p>End</p>",
        image(80, "terri_avnaim_headshot"),
        image(200, ""),
        image(72, "Ann Lee’s Profile Picture"),
        image(24, "github_original_white")
    ));
    let screen = preview(body, &DEFAULT, "End");
    let shown: Vec<_> = pane(&screen)
        .iter()
        .map(|r| r.trim().to_owned())
        .filter(|r| !r.is_empty() && !r.starts_with('─'))
        .collect();
    // A link's own icon keeps what its file says it shows.
    assert_eq!(shown, ["Above", "Ann Lee", "Engineer", "github", "End"]);
}

// A product's picture and a banner over its button open what the words
// beside them do: `[link]` on each was a column of noise in a shop's mail.
#[test]
fn a_picture_link_whose_page_the_words_open_shows_no_label() {
    let picture = |href: &str| {
        format!(
            "<a href=\"{href}\"><img src=\"https://cdn.example/p.png\" width=\"240\" alt=\"\"></a>"
        )
    };
    let body = html(&format!(
        "{}<p><a href=\"https://shop.example/kettle?from=title\">Kettle</a></p>\
         {}<p><a href=\"https://t.example/2\">See more</a></p>{}<p>End</p>",
        picture("https://shop.example/kettle?from=picture"),
        picture("https://t.example/1"),
        picture("https://elsewhere.example/"),
    ));
    let screen = preview(body, &DEFAULT, "End");
    let labels: usize = pane(&screen).iter().map(|r| r.matches('[').count()).sum();
    assert_eq!(labels, 1, "{}", screen.text());
    assert!(screen.contains("[elsewhere.example]"), "{}", screen.text());
}

// A cell sized for a product photo stood twelve blank rows high once the
// photo was a label one row high.
#[test]
fn a_box_sized_for_a_picture_shrinks_to_its_label() {
    let body = page("a-box-sized-for-a-picture-shrinks-to-its-label");
    let screen = preview(body, &DEFAULT, "Below");
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    // The label's row and the paragraphs' margins round the table.
    assert_eq!(row("Below") - row("Above"), 4, "{}", rows.join("\n"));
}

// A card's picture is named by its title, which the card shows as text
// further on: both read `Dungeon Crawler Carl` twice.
#[test]
fn an_alt_the_mail_shows_as_a_title_is_dropped() {
    let body = page("an-alt-the-mail-shows-as-a-title-is-dropped");
    let screen = preview(body, &DEFAULT, "Fallout");
    let titles = pane(&screen)
        .iter()
        .filter(|r| r.contains("Dungeon Crawler Carl"))
        .count();
    assert_eq!(titles, 1, "{}", screen.text());
}

// A coloured section that held only a picture stood as an empty frame once
// the picture went: its padding framed nothing.
#[test]
fn a_section_a_gone_picture_leaves_empty_goes() {
    let body = page("a-section-a-gone-picture-leaves-empty-goes");
    let screen = preview(body, &DEFAULT, "End");
    assert_eq!(frames(&screen), 0, "{}", screen.text());
    let rows = pane(&screen);
    let row = |text: &str| rows.iter().position(|r| r.contains(text)).unwrap();
    assert!(row("End") - row("Shop now") <= 3, "{}", rows.join("\n"));
}

// A CI report's status icons repeat each job's name and go: the column
// stood empty under its header in every row.
#[test]
fn a_column_every_picture_left_empty_goes() {
    let row = |job: &str| {
        format!(
            "<tr><td style=\"padding:16px\"><img src=\"https://cdn.example/ok.png\" \
             width=\"24\" height=\"24\" alt=\"{job}\"></td><td>{job} passed</td></tr>"
        )
    };
    let body = html(&format!(
        "<table><thead><tr><th>Status</th><th>Job</th></tr></thead><tbody>{}{}</tbody></table>",
        row("Lint"),
        row("Tests")
    ));
    let screen = preview(body, &DEFAULT, "Tests passed");
    let rows = pane(&screen);
    assert!(
        !rows.iter().any(|r| r.contains("Status")),
        "{}",
        rows.join("\n")
    );
    assert_eq!(at(&screen, "Job").1, at(&screen, "Lint passed").1);
}

// A picture link names nothing, so `[link]` left the reader guessing; its
// address does: the words of its page, or the site a redirect opens.
#[test]
fn a_bare_picture_link_is_named_by_its_address() {
    let picture = |href: &str| {
        format!(
            "<p><a href=\"{href}\"><img src=\"https://cdn.example/p.png\" width=\"400\"></a></p>"
        )
    };
    let body = html(&format!(
        "<p>Above</p>{}{}<p>End</p>",
        picture("https://www.events.example/e/ignite-watch-party-tickets-2004779926728?ref=mail"),
        picture("https://click.bank.example/f/a/Yv9Qtu~~/AAD4-xA~/pEerNWDa"),
    ));
    let screen = preview(body, &DEFAULT, "End");
    assert!(
        screen.contains("[ignite watch party tickets]"),
        "{}",
        screen.text()
    );
    assert!(screen.contains("[bank.example]"), "{}", screen.text());
}

// An alt that ends by calling itself a picture says so about every one:
// the noun goes, and an alt that names nothing else goes whole.
#[test]
fn an_alt_loses_the_noun_that_calls_it_a_picture() {
    let body = page("an-alt-loses-the-noun-that-calls-it-a-picture");
    let screen = preview(body, &DEFAULT, "Below");
    let rows = pane(&screen).join("\n");
    assert!(
        rows.contains("Messaging") && rows.contains("Acme Hotels"),
        "{rows}"
    );
    for noun in ["icon", "Image", "Some", "Logo"] {
        assert!(!rows.contains(noun), "{noun} in\n{rows}");
    }
}

// A store badge is all its link shows: cut to the badge's width its alt
// named no store.
#[test]
fn a_badge_shows_its_whole_alt_where_it_fits() {
    let body = page("a-badge-shows-its-whole-alt-where-it-fits");
    let screen = preview(body, &DEFAULT, "Download");
    let rows = pane(&screen).join("\n");
    assert!(rows.contains("Download on the App Store"), "{rows}");
}

// A card's picture over its caption said the caption twice, in the next
// row of the table, where the text of its own row could not show it.
#[test]
fn an_alt_that_is_the_caption_beside_it_is_dropped() {
    let body = page("an-alt-that-is-the-caption-beside-it-is-dropped");
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen).join("\n");
    assert_eq!(rows.matches("Development").count(), 1, "{rows}");
}

// Six icons named `Acme on …` had no room for six names, and cut to their
// own width each read `Acm…`: the words they share go, and the table sized
// for the icons widens to the names.
#[test]
fn a_row_of_icons_drops_the_words_their_names_share() {
    let icon = |name: &str| {
        format!(
            "<td><a href=\"https://{name}.example\"><img src=\"https://cdn.example/{name}.png\" \
             width=\"32\" height=\"32\" alt=\"Acme on {name}\"></a></td>"
        )
    };

    let icons: String = ["Facebook", "Instagram", "LinkedIn", "YouTube"]
        .into_iter()
        .map(icon)
        .collect();
    let body = html(&format!(
        "<p>Follow us</p><table width=\"140\" style=\"display:inline-block\"><tr>{icons}</tr></table>\
         <p>Thanks for reading, and see you at the next meetup in spring</p>"
    ));
    let screen = preview(body, &DEFAULT, "YouTube");
    let rows = pane(&screen);
    let row = rows.iter().find(|r| r.contains("YouTube")).unwrap();
    assert!(
        row.contains("Facebook") && row.contains("LinkedIn"),
        "{}",
        rows.join("\n")
    );
    assert!(
        !screen.contains("Acme on") && !row.contains('…'),
        "{}",
        rows.join("\n")
    );
}

// The networks a sender is on, three icons and no word over the footer,
// spoke only of the sender: `Facebook Instagram LinkedIn` goes.
#[test]
fn a_bar_of_network_icons_over_the_footer_goes() {
    let icon = |name: &str| {
        format!(
            "<a href=\"https://{name}.example\"><img src=\"https://cdn.example/{name}.png\" \
             width=\"24\" height=\"24\" alt=\"{name}\"></a>"
        )
    };
    let icons: String = ["Facebook", "Instagram", "LinkedIn"]
        .into_iter()
        .map(icon)
        .collect();
    let body = html(&format!(
        "<p>Your order has shipped and will arrive on Friday</p><div>{icons}</div><p>Unsubscribe</p>"
    ));
    let screen = preview(body, &DEFAULT, "Unsubscribe");
    assert!(!screen.contains("Instagram"), "{}", screen.text());
}

// The line that introduced the bar announced nothing once it went.
#[test]
fn a_caption_goes_with_its_bar_of_icons() {
    let body = page("a-caption-goes-with-its-bar-of-icons");
    let screen = preview(body, &DEFAULT, "Thanks for joining");
    assert!(!screen.contains("Find us here"), "{}", screen.text());
}

#[test]
fn a_line_that_is_no_caption_of_a_bar_stays() {
    let body = page("a-line-that-is-no-caption-of-a-bar-stays");
    let screen = preview(body, &DEFAULT, "Thanks for joining");
    assert!(screen.contains("Write to us here:"), "{}", screen.text());
}

// A picture is more than the words under it announce.
#[test]
fn a_picture_over_the_caption_of_a_bar_stays() {
    let icon = |name: &str| {
        format!(
            "<a href=\"https://{name}.example\"><img src=\"{name}.png\" height=\"24\" alt=\"{name}\"></a>"
        )
    };
    let icons = icon("One") + &icon("Two") + &icon("Three");
    let body = html(&format!(
        "<p>Your order has shipped and will arrive on Friday</p>\
         <div><img src=\"p.png\" alt=\"The team\" width=\"300\" height=\"200\"><br>Find us here:</div>\
         <div>{icons}</div><p>Unsubscribe</p>"
    ));
    let screen = preview(body, &DEFAULT, "Unsubscribe");
    assert!(!screen.contains("Three"), "{}", screen.text());
    assert!(screen.contains("The team"), "{}", screen.text());
}

// A link or a cell sized for its picture cut the picture's name to that
// size: `Тел…` in 32 px, `[revolut.co…` in 100 px.
#[test]
fn a_box_sized_for_a_picture_widens_to_its_name() {
    let body = page("a-box-sized-for-a-picture-widens-to-its-name");
    let screen = preview(body, &DEFAULT, "End");
    assert!(screen.contains("Telegram"), "{}", screen.text());
    assert!(screen.contains("[bank.example]"), "{}", screen.text());
}

// `dots`, `car`, `flag`: an alt of one lowercase word is the picture's
// file name, and beside the text it decorates it read as a stray word.
#[test]
fn an_alt_that_is_a_file_name_is_dropped() {
    let body = page("an-alt-that-is-a-file-name-is-dropped");
    let screen = preview(body, &DEFAULT, "End");
    assert!(!screen.contains("dots"), "{}", screen.text());
    // All its link shows, the word still names the link.
    assert!(screen.contains("facebook"), "{}", screen.text());
}

// An alt that describes the picture, written for a screen reader, is a
// sentence about a photo the reader cannot see.
#[test]
fn an_alt_that_describes_its_picture_is_dropped() {
    let body = page("an-alt-that-describes-its-picture-is-dropped");
    let screen = preview(body, &DEFAULT, "Below");
    assert!(!screen.contains("audience"), "{}", screen.text());
}

// The sender's logo over the first words or under the last says only who
// sent the mail, which the header says already.
#[test]
fn the_logo_at_either_end_of_the_mail_is_dropped() {
    let body = page("the-logo-at-either-end-of-the-mail-is-dropped");
    let screen = preview(body, &DEFAULT, "Bye");
    assert!(!screen.contains("Acme"), "{}", screen.text());
    assert!(screen.contains("Spring sale"), "{}", screen.text());
}

// Pictures without alt fall back to title, leading picture nouns go, case
// differences still count as repeats, and tracker domains read as `[link]`.
#[test]
fn title_fallback_leading_nouns_case_duplicates_and_trackers() {
    let body = page("title-fallback-leading-nouns-case-duplicates-and-trackers");
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen).join("\n");
    assert!(rows.contains("Instagram"), "{rows}");
    assert!(
        rows.contains("star rating") && !rows.contains("icon"),
        "{rows}"
    );
    assert!(
        rows.contains("the lobby") && !rows.contains("of the lobby"),
        "{rows}"
    );
    assert!(!rows.contains("ACME"), "{rows}");
    assert!(
        rows.contains("[link]") && !rows.contains("sendgrid"),
        "{rows}"
    );
}

// A picture's alt the next words say read twice when a fluid layout put
// the words in another column's table: `lea… Learn more`.
#[test]
fn an_alt_the_next_words_say_is_dropped() {
    let column = |width: u8, content: &str| {
        format!(
            "<div style=\"display:inline-block;width:{width}%;vertical-align:top\">\
             <table width=\"100%\"><tr><td>{content}</td></tr></table></div>"
        )
    };

    let body = html(&format!(
        "<p>Ship faster with the new version.</p><div style=\"width:300px\">{}{}</div><p>End</p>",
        column(
            19,
            "<a href=\"https://t.example/1\"><img src=\"https://cdn.example/arrow.png\" \
             width=\"30\" alt=\"learn more\"></a>"
        ),
        column(81, "<a href=\"https://t.example/2\">Learn more</a>")
    ));
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen).join("\n");
    assert_eq!(rows.to_lowercase().matches("lea").count(), 1, "{rows}");
}

// A template names its icons in camel case, `TelegramIcon`, and the noun
// that only calls each a picture cut the store names short in a row.
#[test]
fn a_camel_case_alt_drops_its_picture_noun() {
    let icon = |alt: &str| {
        format!(
            "<a href=\"https://{alt}.example/\"><img src=\"https://cdn.example/i.png\" width=\"48\" \
             height=\"48\" alt=\"{alt}\"></a>"
        )
    };
    let body = html(&format!(
        "<p>Install the app</p><p>{} {} {}</p><p>End</p>",
        icon("RuStoreIcon"),
        icon("googlePlayLogo"),
        icon("vkIcon")
    ));
    let screen = preview(body, &DEFAULT, "End");
    let rows = pane(&screen);
    let row = rows.iter().find(|r| r.contains("RuStore")).unwrap();
    assert_eq!(
        row.split_whitespace().collect::<Vec<_>>(),
        ["RuStore", "googlePlay", "vk"]
    );
}

// Two store badges with no alt opened one redirect, and a job digest
// read `[yandex.com[yandex.com]` where one name said all there was.
#[test]
fn pictures_linking_one_page_name_it_once() {
    let badge = |href: &str| {
        format!("<a href=\"{href}\"><img src=\"https://cdn.example/b.png\" width=\"82\"></a>")
    };
    let body = html(&format!(
        "<p>Get the app</p><p>{} {} {}</p><p>End</p>",
        badge("https://apps.example/serve/1"),
        badge("https://apps.example/serve/1"),
        badge("https://apps.example/serve/2")
    ));
    let screen = preview(body, &DEFAULT, "End");
    let labels: usize = pane(&screen)
        .iter()
        .map(|r| r.matches("[apps.example]").count())
        .sum();
    assert_eq!(labels, 2, "{}", screen.text());
}

// A mail drawn whole as pictures says in their alts all it has to say;
// with each long alt gone as a photo's description, only its footer showed.
#[test]
fn a_mail_told_in_pictures_keeps_their_descriptions() {
    let body = page("a-mail-told-in-pictures-keeps-their-descriptions");
    let screen = preview(body, &DEFAULT, "Unsubscribe");
    let rows = pane(&screen).join("\n");
    assert!(rows.contains("Up to 20% off at launch."), "{rows}");
    assert!(rows.contains("Why choose it?"), "{rows}");
}

// A gone picture's cell kept its half of the table where a spanning row
// stopped the column going, and the card's words began mid-pane.
#[test]
fn a_column_emptied_of_its_picture_gives_up_its_width() {
    let body = page("a-column-emptied-of-its-picture-gives-up-its-width");
    let screen = preview(body, &DEFAULT, "End");
    let (_, words) = at(&screen, "Winter in Seoul");
    let (_, end) = at(&screen, "End");
    assert!(words <= end + 4, "{}", screen.text());
}

// Each badge takes a share of its cell, and the cell only the badge's label.
#[test]
fn two_badges_side_by_side_are_set_apart() {
    let body = page("two-badges-side-by-side-are-set-apart");
    let screen = preview(body, &DEFAULT, "Google Play");
    assert!(
        screen.contains("Download on the App Store Get it on Google Play"),
        "{}",
        screen.text()
    );
}

// A least width, even of 0, tells litehtml the image may shrink to it.
#[test]
fn a_least_width_of_an_image_does_not_cut_its_label() {
    let body = page("a-least-width-of-an-image-does-not-cut-its-label");
    let screen = preview(body, &DEFAULT, "to the end");
    assert!(
        screen.contains("Download on the App Store"),
        "{}",
        screen.text()
    );
}

// Two inline-blocks of half a row each: the picture's one showed nothing,
// and the words stood in the half left, in the middle of the pane.
#[test]
fn a_column_of_a_gone_picture_leaves_its_row() {
    let body = page("a-column-of-a-gone-picture-leaves-its-row");
    let screen = preview(body, &DEFAULT, "Learn more");
    let line = "From new builds to major updates, see which projects won a share of the";
    assert_eq!(at(&screen, line).0, at(&screen, "Learn more").0 - 2);
    let left = at(&screen, "A title").1;
    assert_eq!(at(&screen, "Learn more").1, left);
    assert!(left <= 46, "{}", screen.text());
}

// The same for a column inside a column, which keeps to its own half.
#[test]
fn a_column_nested_in_a_column_leaves_its_row() {
    let body = page("a-column-nested-in-a-column-leaves-its-row");
    let screen = preview(body, &DEFAULT, "End of the list");
    let (row, left) = at(&screen, "Written by somebody on the team");
    assert_eq!(left, at(&screen, "End of the list").1, "{}", screen.text());
    assert_eq!(at(&screen, "Second").0, row, "{}", screen.text());
}

// A box of 100% and its padding is wider than the one round it, which only
// showed once a column filled it: the ends of the lines were clipped.
#[test]
fn a_column_that_fills_its_row_keeps_inside_its_padding() {
    let body = page("a-column-that-fills-its-row-keeps-inside-its-padding");
    let screen = preview(body, &DEFAULT, "besides.");
    let text = pane(&screen).join(" ");
    let words: Vec<&str> = text.split_whitespace().collect();
    let line = "Select a trusted location like your home or work, and then one more place besides.";
    assert!(words.join(" ").contains(line), "{}", screen.text());
}

// With one of three gone the other two take half the row each.
#[test]
fn columns_left_share_the_width_of_a_gone_one() {
    let body = page("columns-left-share-the-width-of-a-gone-one");
    let screen = preview(body, &DEFAULT, "End");
    let (row, first) = at(&screen, "First column of words here");
    assert_eq!(first, at(&screen, "End").1, "{}", screen.text());
    assert_eq!(at(&screen, "Second"), (row, first + 35));
}
