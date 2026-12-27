open() { sc notify sheet "${1:-ours}"; sleep 1.3; }
close() { sc notify sheetclose; sleep 1.2; }
sc launch app
open
rec 60-slider-across-then-down 4 drag:0.1,1.5,0.3,100,575,220,575,230,850; shot 60
rec 61-slider-across-then-up 4 drag:0.1,1.5,0.3,300,575,200,575,190,300; shot 61
rec 62-slider-slanting-down 4 drag:0.1,1.2,0.3,100,575,240,650; shot 62
rec 63-slider-scrolls-up 4 drag:0.05,0.5,0.4,200,580,200,520; shot 63
rec 64-back-to-top 4 drag:0.05,0.5,0.4,60,600,60,700; shot 64
rec 65-drag-from-top-closes 3 drag:0.05,0.6,0.0,60,625,60,850; shot 65; close
open; rec 66-slider-down-closes 3 drag:0.05,0.6,0.0,200,575,205,820; close
open; rec 67-slanting-close 3 drag:0.05,0.6,0.0,60,625,130,850; close
open; hid tap:300,665 wait:1.5; rec 68-return 3 tap:365,770; shot 68
hid wait:0.5; rec 69-keyboard-drag-closes 4 drag:0.05,0.6,0.0,60,330,60,600; shot 69; close
for n in 1 2 3; do open; rec 70-drag-close-$n 3 drag:0.05,0.6,0.0,60,625,60,850; close; done
rec 71-notebook-alone 4 drag:0.05,0.6,0.0,200,200,200,450
open; rec 72-notebook-behind 4 drag:0.05,0.6,0.0,200,200,200,450; close
