//! Clients e-mail visés par l'Aperçu et l'Installation (maquettes, fiches 04 et 05) : ce
//! que chacun accepte, pour la simulation et le choix des images.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Client {
    #[default]
    OutlookClassic,
    NewOutlook,
    Gmail,
    AppleMail,
    Thunderbird,
    Mobile,
}

impl Client {
    pub const ALL: [Client; 6] = [Client::OutlookClassic, Client::NewOutlook, Client::Gmail, Client::AppleMail, Client::Thunderbird, Client::Mobile];

    pub fn key(self) -> &'static str {
        match self {
            Client::OutlookClassic => "preview.client_outlook",
            Client::NewOutlook => "preview.client_new_outlook",
            Client::Gmail => "preview.client_gmail",
            Client::AppleMail => "preview.client_apple",
            Client::Thunderbird => "preview.client_thunderbird",
            Client::Mobile => "preview.client_mobile",
        }
    }

    /// Légende de la simulation (ce qui est simulé).
    pub fn note_key(self) -> &'static str {
        match self {
            Client::OutlookClassic => "preview.note_outlook",
            Client::NewOutlook => "preview.note_new_outlook",
            Client::Gmail => "preview.note_gmail",
            Client::AppleMail => "preview.note_apple",
            Client::Thunderbird => "preview.note_thunderbird",
            Client::Mobile => "preview.note_mobile",
        }
    }

    /// Moteur de Word : pas de `border-radius`, coins carrés.
    pub fn square_corners(self) -> bool {
        self == Client::OutlookClassic
    }

    /// Largeur du faux message (px).
    pub fn message_width(self) -> f32 {
        if self == Client::Mobile { 360.0 } else { 640.0 }
    }

    /// Les images intégrées (`data:`) n'y sont pas affichées.
    pub fn blocks_embedded_images(self) -> bool {
        self == Client::Gmail
    }
}
