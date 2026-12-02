// A driver's ConfigParser on the stack: the game's class is a view of a Rust parser since R6 WON lobby and network
// round 46 (ConfigParser::New / Free), so a scope holds one in a box, freed at its end.
#ifndef WON_PARSER_BOX_H
#define WON_PARSER_BOX_H
template <class P> struct WonParserBox {
    P* p = P::New();
    ~WonParserBox() { P::Free(this->p); }
};
#define WON_STACK_PARSER(name) WonParserBox<ConfigParser> name##Box; ConfigParser& name = *name##Box.p
#endif
