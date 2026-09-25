// Bật cho Firefox đọc userChrome.css / userContent.css (bắt buộc để tuỳ biến giao diện)
user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);

// Explicitly preserve Firefox's native drag-tab-to-new-window behavior.
user_pref("browser.tabs.allowTabDetach", true);
