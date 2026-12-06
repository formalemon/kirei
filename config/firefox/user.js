// Firefox preferences, applied at every start. Linked into each profile as
// user.js by ./install.

// Let chrome/userChrome.css style the interface.
user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);

// No white flash before a page draws: the new tab and blank pages follow
// the theme (see userContent.css).
user_pref("browser.display.use_system_colors", false);
// Hard shadows and the ink need nothing rounded or blurred behind them.
user_pref("widget.gtk.rounded-bottom-corners.enabled", false);
