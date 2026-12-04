// the lobby's formatted texts, cut from ee/wonapi/WONLobbyResource.h (R6 WON round 55: the game formats in Rust,
// localize.rs): included at namespace scope when EE_WON_DRIVER is defined
// the lobby's formatted texts (0x34a100, cdecl; StringLocalize::GetStr: localize.rs): the format with <s1>, <s2> and
// <s3> replaced by the given strings
inline GUIString LobbyFormatString(const GUIString& f, const GUIString& a) { return (GUIStringData*)ee_won_gui_localize(&f, &a, NULL, NULL, 1); }
inline GUIString LobbyFormatString2(const GUIString& f, const GUIString& a, const GUIString& b) { return (GUIStringData*)ee_won_gui_localize(&f, &a, &b, NULL, 2); }
inline GUIString LobbyFormatString3(const GUIString& f, const GUIString& a, const GUIString& b, const GUIString& c)
{ return (GUIStringData*)ee_won_gui_localize(&f, &a, &b, &c, 3); }
