//! Unified About metadata, Privacy Policy, and Terms & Conditions for Minimaldoro.
//!
//! Both `FirstRunModal` and `AboutModal` render directly from these constants so
//! the legal text accepted at onboarding is verbatim identical to the policy
//! shown in About & Legal.

/// A structured heading/body pair for legal documentation views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegalSection {
    pub heading: &'static str,
    pub body: &'static str,
}

/// Date of the latest revision of Minimaldoro's Privacy Policy and Terms.
pub const LAST_UPDATED: &str = "December 2026";

/// Semantic version of the application taken from `Cargo.toml`.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Primary author attribution.
pub const AUTHOR_NAME: &str = "psb-001";

/// Author profile URL.
pub const AUTHOR_URL: &str = "https://github.com/psb-001";

/// Open-source license identifier.
pub const LICENSE_NAME: &str = "MIT License";

/// Public source repository URL.
pub const REPO_URL: &str = "https://github.com/psb-001/minimaldoro";

/// Project documentation and landing page URL.
pub const HOMEPAGE_URL: &str = "https://psb-001.github.io/minimaldoro/";

/// Public issue tracker URL.
pub const ISSUES_URL: &str = "https://github.com/psb-001/minimaldoro/issues";

/// Full license text URL in the source repository.
pub const LICENSE_URL: &str = "https://github.com/psb-001/minimaldoro/blob/main/LICENSE";

/// Concise product overview shown on the About tab.
pub const APP_SUMMARY: &str = "A native, GPU-rendered desktop countdown timer and event tracker \
    built with Rust and Rune. Track upcoming dates, pin crisp widgets to your desktop, and stay \
    ahead of every milestone — completely offline and private.";

/// Unified Privacy Policy sections shared verbatim by First Run and About.
pub const PRIVACY_SECTIONS: &[LegalSection] = &[
    LegalSection {
        heading: "1. 100% Local SQLite Storage",
        body: "All event titles, target dates, optional times, notes, color themes, reminder \
            preferences, recurrence rules, application settings, and pinned desktop widget \
            positions are stored exclusively in a local SQLite database inside your operating \
            system's standard user data directory. Minimaldoro has no cloud accounts and never \
            syncs your data to external servers.",
    },
    LegalSection {
        heading: "2. Zero Telemetry & Zero Background Network Requests",
        body: "The Minimaldoro desktop application collects zero telemetry, zero usage analytics, \
            and zero crash reports. It makes zero background network requests — including zero \
            external web-font requests, zero remote asset fetches, and zero tracking beacons. \
            Everything renders locally and works fully offline. External links (such as GitHub \
            or documentation) open in your default browser only when you explicitly click them.",
    },
    LegalSection {
        heading: "3. Native Notifications & System Integration",
        body: "Event reminders are computed locally against your system clock and delivered \
            through your operating system's native notification service. Optional Launch on \
            Login registers only with your current user account's native startup mechanism \
            (Login Items on macOS, Startup Registry on Windows, or XDG Autostart on Linux) and \
            never requires administrator privileges. Minimaldoro never logs or transmits \
            notification contents.",
    },
    LegalSection {
        heading: "4. Pinned Desktop Widgets",
        body: "When you pin an event to your desktop, Minimaldoro saves the widget's screen \
            coordinates, size, window layer, and visual style locally in SQLite so it restores \
            where you left it. Connected monitor bounds are read locally solely to keep widgets \
            reachable on screen.",
    },
    LegalSection {
        heading: "5. Manual JSON Backups",
        body: "When you choose to export or import a JSON backup, Minimaldoro reads from or \
            writes only to the file path you explicitly select through your operating system's \
            native file dialog. You retain complete ownership and control over exported backups.",
    },
    LegalSection {
        heading: "6. Policy Updates & Contact",
        body: "Because Minimaldoro collects no contact details or accounts, any material \
            updates to this Privacy Policy are distributed with application releases and \
            surfaced inside the app. Questions or privacy inquiries can be filed at \
            https://github.com/psb-001/minimaldoro/issues.",
    },
];

/// Unified Terms & Conditions sections shared verbatim by First Run and About.
pub const TERMS_SECTIONS: &[LegalSection] = &[
    LegalSection {
        heading: "1. Acceptance of Terms",
        body: "By downloading, installing, or using Minimaldoro, you agree to be bound by these \
            Terms & Conditions and the accompanying Privacy Policy. If you do not agree, please \
            do not use the application.",
    },
    LegalSection {
        heading: "2. Open-Source MIT License",
        body: "Minimaldoro is free, open-source software licensed under the MIT License. You may \
            use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of \
            the software in accordance with the license published at \
            https://github.com/psb-001/minimaldoro.",
    },
    LegalSection {
        heading: "3. Disclaimer of Warranty",
        body: "THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR \
            IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS \
            FOR A PARTICULAR PURPOSE, AND NONINFRINGEMENT.",
    },
    LegalSection {
        heading: "4. Limitation of Liability",
        body: "IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, \
            DAMAGES, OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT, OR OTHERWISE, \
            ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER \
            DEALINGS IN THE SOFTWARE.",
    },
    LegalSection {
        heading: "5. Data Responsibility & Suitable Use",
        body: "Because all data is stored locally on your machine, you are responsible for \
            maintaining backups of important events (using Minimaldoro's JSON Export or your \
            system backup tools). Minimaldoro is a personal productivity and countdown utility \
            and is not intended for safety-critical, medical, or life-critical alerting.",
    },
    LegalSection {
        heading: "6. Project Resources & Changes to Terms",
        body: "Source code is available at https://github.com/psb-001/minimaldoro, project \
            documentation at https://psb-001.github.io/minimaldoro/, and issue tracking at \
            https://github.com/psb-001/minimaldoro/issues. We may revise these Terms in future \
            releases; continued use after material updates are presented constitutes acceptance.",
    },
];
