// the members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h's WONRectangle (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void DoIntersect(const WONRectangle& o) { this->Set(ee_won_gui_rect_intersect(this->Rust(), o.Rust())); }
    bool Intersects(const WONRectangle& o) const { return ee_won_gui_rect_intersects(this->Rust(), o.Rust()); }
    EeWonRect Rust() const { EeWonRect e = { this->x, this->y, this->width, this->height }; return e; }
    void Set(const EeWonRect& e) { this->x = e.x; this->y = e.y; this->width = e.width; this->height = e.height; }
    int Right() const { return this->x+this->width; }
    int Bottom() const { return this->y+this->height; }
