//! Bodies of the favourite endpoints of `mtg-server`: `GET /api/favourites/precons`, `PUT` and `DELETE
//! /api/favourites/precons/{code}`; `GET` and `PUT /api/favourites/gifs`, `DELETE /api/favourites/gifs/{id}`. A
//! favourite is a pointer to a precon or a GIF, never a copy; the errors use `DeckErrorCode`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::chat::ChatGif;

/// The answer of `GET /api/favourites/precons`: the codes of the precons the account starred that the
/// server still has, the newest star first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FavouritePrecons {
    /// The precon codes, each as in `PreconListItem::code`.
    pub codes: Vec<String>,
}

/// A GIF an account keeps: the body of `PUT /api/favourites/gifs` and an entry of [`FavouriteGifs`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FavouriteGif {
    /// The GIF as a line of the chat holds it.
    pub gif: ChatGif,
    /// The address of the small picture for a grid; absent for a GIF taken from a line of the chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub small: Option<String>,
}

/// The answer of `GET /api/favourites/gifs`: what the account keeps, the newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FavouriteGifs {
    /// The GIFs.
    pub gifs: Vec<FavouriteGif>,
}
