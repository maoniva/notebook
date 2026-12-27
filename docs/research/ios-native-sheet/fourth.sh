open() { sc notify sheet "${1:-ours}"; sleep 1.3; }
close() { sc notify sheetclose; sleep 1; }
sc launch app
up=drag:0.05,0.5,0.4,60,800,60,600
open; hid $up wait:1; rec 30-back 4 drag:0.05,1.5,0.6,60,600,60,860; close
open; hid $up wait:1; hid $up wait:1; rec 31-back-from-700 4 drag:0.05,0.8,0.6,60,700,60,860; close
# typing
open; rec 32-focus 4 tap:300,665; shot 32-focus
hid labels
rec 33-typing 8 wait:0.3 soft:Hello; shot 33-typing
sc notify sheetdump; sleep 1; cp "$(data)/Documents/state.json" $out/33-state.json
rec 34-keyboard-goes 4 drag:0.05,0.6,0.0,60,200,60,420; shot 34-notebook-scrolled-with-keyboard
close; shot 35-closed-with-keyboard
