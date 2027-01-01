// Let Firefox load userChrome.css / userContent.css (required for UI customization)
user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);

// Explicitly preserve Firefox's native drag-tab-to-new-window behavior.
user_pref("browser.tabs.allowTabDetach", true);
