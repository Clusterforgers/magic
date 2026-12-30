//! Which GIFs pass: only pictures that lie on the media hosts of the service (`docs/chat.md`, GIFs).

use mtg_protocol::chat::{ChatGif, MAX_GIF_SIDE, MAX_GIF_TEXT};

/// Where the service keeps its pictures; the page asks the same list (`features/chat/gif/klipy.ts`).
const MEDIA: [&str; 1] = ["https://static.klipy.com/"];

/// Whether `gif` is a picture on a media host of the service, by an address that can mean nothing else.
pub(crate) fn is_the_services(gif: &ChatGif) -> bool {
    let sides = 1..=MAX_GIF_SIDE;
    is_media(&gif.url)
        && !gif.id.is_empty()
        && !gif.id.contains(char::is_control)
        && is_short(&gif.id)
        && is_short(&gif.title)
        && sides.contains(&gif.width)
        && sides.contains(&gif.height)
}

/// Whether `text` is no longer than a name, address or title may be.
fn is_short(text: &str) -> bool {
    text.chars().count() <= MAX_GIF_TEXT
}

/// Whether `url` is the address of a picture on a media host of the service and carries nothing else.
pub(crate) fn is_media(url: &str) -> bool {
    let path = MEDIA
        .iter()
        .find_map(|media| url.strip_prefix(media))
        .unwrap_or_default();
    // No query, so an address cannot carry anything about the reader or the writer.
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.');
    let picture = [".gif", ".webp"].iter().any(|end| path.ends_with(end));
    picture
        && path.chars().all(plain)
        && !path.contains("..")
        && !path.starts_with('/')
        && !path.contains("//")
        && is_short(url)
}

#[cfg(test)]
mod tests {
    //! Goal: only a picture on the service's own host passes, however an address is dressed up.
    use super::*;
    use rstest::rstest;

    fn gif(url: &str) -> ChatGif {
        ChatGif {
            id: "happy-cat".to_owned(),
            url: url.to_owned(),
            width: 300,
            height: 200,
            title: "Happy cat".to_owned(),
        }
    }

    #[rstest]
    #[case::gif("https://static.klipy.com/ii/ab12/cd/x_Y-1.gif", true)]
    #[case::webp("https://static.klipy.com/ii/ab12/x.webp", true)]
    #[case::another_host("https://example.com/x.gif", false)]
    #[case::a_host_that_starts_alike("https://static.klipy.com.example.com/x.gif", false)]
    #[case::a_user_before_a_host("https://static.klipy.com@example.com/x.gif", false)]
    #[case::the_name_in_a_path("https://example.com/static.klipy.com/x.gif", false)]
    #[case::not_encrypted("http://static.klipy.com/x.gif", false)]
    #[case::a_script("javascript:alert(1)//static.klipy.com/x.gif", false)]
    #[case::a_query("https://static.klipy.com/x.gif?who=ada", false)]
    #[case::a_query_that_ends_right("https://static.klipy.com/x?y=.gif", false)]
    #[case::a_way_up("https://static.klipy.com/../x.gif", false)]
    #[case::two_slashes("https://static.klipy.com//example.com/x.gif", false)]
    #[case::a_page("https://static.klipy.com/x.html", false)]
    #[case::a_space("https://static.klipy.com/x y.gif", false)]
    #[case::nothing("", false)]
    fn an_address_passes_only_on_the_media_host(#[case] url: &str, #[case] passes: bool) {
        assert_eq!(is_the_services(&gif(url)), passes);
    }

    #[rstest]
    #[case::no_width(|gif: &mut ChatGif| gif.width = 0)]
    #[case::huge(|gif: &mut ChatGif| gif.height = MAX_GIF_SIDE + 1)]
    #[case::no_name(|gif: &mut ChatGif| gif.id.clear())]
    #[case::a_name_with_a_control(|gif: &mut ChatGif| gif.id.push('\0'))]
    #[case::a_long_title(|gif: &mut ChatGif| gif.title = "x".repeat(MAX_GIF_TEXT + 1))]
    #[case::a_long_address(|gif: &mut ChatGif| gif.url = format!("https://static.klipy.com/{}.gif", "x".repeat(MAX_GIF_TEXT)))]
    fn a_picture_out_of_bounds_does_not_pass(#[case] change: fn(&mut ChatGif)) {
        let mut one = gif("https://static.klipy.com/x.gif");
        assert!(is_the_services(&one));
        change(&mut one);
        assert!(!is_the_services(&one));
    }
}
