/* TEST ONLY: the presentation bridge's host in the harness self test (selftest_inproc.py). It stands in for the game
 * image: the GX test hooks (GXTestSetPresentHook / GXTestReadFrame), a UI manager with one form of two controls (a
 * plain control with a 0x3f0 trigger event and a check box), and the member functions the bridge calls by RVA
 * (TSCriticalSection::TryEnter/Leave, UIControl::GetTriggerEvent/FireTriggerEvent, UICheckBox::SetChecked/
 * GetIsChecked, and UIManager.cpp's EETestUI* for the UI lock, the form stack and a form's id and controls).
 * selftest_inproc.py compiles TestPresentation.dll with this exe's RVAs (nm), then runs it in
 * build/boot/selftest_stage: the exe loads the bridge, presents two frames and checks what the bridge did. */
#include <windows.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>

#define HOOK __attribute__((noinline, used))

typedef struct { void **vtbl; int checked; int trigger; } Control;
typedef struct { void *vtbl; char pad[3]; void *controls_before; Control **controls; char pad2[5]; unsigned long count;
                 void *pad3; unsigned long id; } Form;
typedef struct { void *vtbl; void *critical; void *pad[3]; Form **forms_first; Form **forms_last; void *forms_end; } Manager;
/* a UIEvent (LLE/UI round 11): the count's kind word and count, mInitializeCount, the kind (3: a screen event), its code */
typedef struct { void *ref_kind; unsigned long count, pad; unsigned long init; unsigned int kind; unsigned long long args[3]; } Event;

static Event trigger_event = { NULL, 1, 0, 0, 3, { 0x42, 0, 0 } };
void *selftest_checkbox_vtbl[4];   /* the check box's class (EETestUIControlIs answers by it) */
void *selftest_control_vtbl[4];
void *selftest_unused[4];         /* every bridge name the host does not implement (data: a call would crash) */
static int critical_object, critical_depth, fired, fired_id;
static Control controls[2] = { { selftest_control_vtbl, 0, 1 }, { selftest_checkbox_vtbl, 0, 0 } };
static Control *control_list[2] = { &controls[0], &controls[1] };
static Form form = { NULL, {0}, NULL, control_list, {0}, 2, NULL, 7 };
static Form *form_stack[1] = { &form };
static Manager manager = { NULL, &critical_object, {0}, form_stack, form_stack + 1, form_stack + 1 };
Manager *selftest_ui_manager = &manager;   /* gUIManager */

HOOK unsigned char selftest_try_enter(void *self) { if (self != &critical_object) return 0; critical_depth++; return 1; }
HOOK void selftest_enter(void *self) { (void)self; critical_depth++; }
HOOK void selftest_leave(void *self) { if (self == &critical_object) critical_depth--; }
HOOK void *selftest_get_trigger(Control *self, unsigned long id) { return self->trigger && id == 0x3f0 ? &trigger_event : NULL; }
HOOK void selftest_fire_trigger(Control *self, unsigned long id) { fired = (int)(self - controls) + 1; fired_id = (int)id; }
HOOK void selftest_set_checked(Control *self, unsigned char on) { self->checked = on; }
HOOK unsigned char selftest_get_checked(Control *self) { return (unsigned char)self->checked; }
/* ee_ui direct.rs EETestUIControlIs: the control's class by name (the controls have no vtable since LLE/UI round 11) */
HOOK unsigned char selftest_control_is(Control *self, const char *name)
{ return self->vtbl == selftest_checkbox_vtbl && !strcmp(name, "UICheckBox"); }
/* UIManager.cpp's EETestUI* (the manager's and forms' state is not at offsets) */
HOOK void *selftest_ui_lock(Manager *m) { return m->critical; }
HOOK unsigned long selftest_ui_form_count(Manager *m) { return (unsigned long)(m->forms_last - m->forms_first); }
HOOK Form *selftest_ui_form(Manager *m, unsigned long i) { return m->forms_first[i]; }
HOOK unsigned long selftest_form_id(Form *f) { return f->id; }
HOOK unsigned long selftest_form_control_count(Form *f) { return f->count; }
HOOK Control *selftest_form_control(Form *f, unsigned long i) { return f->controls[i]; }
/* EETestFixture.cpp's EETestCommsRefresh (the probe's communications mirror): nothing to mirror here */
static int comms_refreshes;
HOOK void selftest_comms_refresh(void) { comms_refreshes++; }

typedef void (*PresentHook)(HWND, void *);
static PresentHook present;
HOOK void selftest_set_present_hook(PresentHook hook) { present = hook; }   /* GXTestSetPresentHook */
static unsigned frame_reads;
HOOK long selftest_read_frame(void *frame, void *out, unsigned long capacity, unsigned long *width, unsigned long *height)
{                                                                              /* GXTestReadFrame */
    frame_reads++;
    *width = 4; *height = 2;
    if (!out) return 0;
    if (capacity < 32 || frame != (void *)&form) return 1;
    for (int i = 0; i < 8; i++) ((DWORD *)out)[i] = 0xff000000u | (DWORD)(i * 0x112233);
    return 0;
}

static void command(const char *text)
{
    FILE *f = fopen("test.command", "w");
    if (f) { fputs(text, f); fclose(f); }
}

static int contains(const char *file, const char *text)
{
    char buf[4096] = {0};
    FILE *f = fopen(file, "r");
    if (!f) return 0;
    fread(buf, 1, sizeof buf - 1, f);
    fclose(f);
    return strstr(buf, text) != NULL;
}

int main(int argc, char **argv)
{
    if (argc > 1 && !strcmp(argv[1], "--offsets"))
        return 0;   /* no offsets: the bridge asks the EETestUI* functions */
    DeleteFileA("test.command"); DeleteFileA("ui-state.txt"); DeleteFileA("render.bmp");
    command("1 click 7 0\n");
    HMODULE bridge = LoadLibraryA("TestPresentation.dll");
    int hooked = present != NULL;
    if (present) present(NULL, &form);              /* frame dump + UI fixture: state, then the click */
    int clicked = fired == 1 && fired_id == 0x3f0;
    int state1 = contains("ui-state.txt", "form 7 controls 2") && contains("ui-state.txt", "stack 7")
                 && contains("ui-state.txt", "check 1 0");
    char rva[64];
    snprintf(rva, sizeof rva, "control 0 event-rva 00000003 screen 42");
    int event_rva = contains("ui-state.txt", rva);
    command("2 check 7 1 1\n");
    Sleep(1100);                                    /* the fixture runs at most once a second */
    if (present) present(NULL, &form);
    Sleep(1100);
    if (present) present(NULL, &form);              /* the state after the check */
    int checked = controls[1].checked == 1 && contains("ui-state.txt", "check 1 1") && contains("ui-state.txt", "command 2");
    FILE *bmp = fopen("render.bmp", "rb");
    unsigned char head[54 + 32] = {0};
    size_t got = bmp ? fread(head, 1, sizeof head, bmp) : 0;
    if (bmp) fclose(bmp);
    int frame = got == sizeof head && head[0] == 'B' && head[1] == 'M' && *(LONG *)(head + 18) == 4
                && *(LONG *)(head + 22) == -2 && *(DWORD *)(head + 54 + 4 * 5) == (0xff000000u | 5 * 0x112233);
    printf("bridge %d hooked %d frame %d reads %u state %d event_rva %d clicked %d checked %d critical %d\n",
           bridge != NULL, hooked, frame, frame_reads, state1, event_rva, clicked, checked, critical_depth);
    return 0;
}
