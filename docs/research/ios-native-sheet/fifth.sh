open() { sc notify sheet "${1:-ours}"; sleep 1.3; }
close() { sc notify sheetclose; sleep 1; }
sc launch app
up=drag:0.05,0.5,0.4,60,800,60,600
open; rec 40-scroll-up 3 $up; rec 41-back-slow-600 5 drag:0.05,1.5,0.6,60,600,60,860; shot 41; close
open; hid $up wait:1; rec 42-back-quick 4 drag:0.05,0.4,0.3,60,600,60,860; shot 42; close
open; rec 43-drag-from-top-closes 3 drag:0.05,0.6,0.0,60,625,60,850; shot 43; close
open; rec 44-flick-from-top 3 drag:0.02,0.15,0.0,60,625,60,800; close
open; rec 45-slider-across 3 drag:0.1,1.2,0.3,100,575,200,575; shot 45
rec 46-slider-across-then-down 4 drag:0.1,1.5,0.3,100,575,220,575,230,850; shot 46
rec 47-slider-across-then-up 4 drag:0.1,1.5,0.3,300,575,200,575,190,300; shot 47
rec 48-slider-scrolls-up 4 drag:0.05,0.5,0.4,200,580,200,520; shot 48; close
open; rec 49-slider-down-closes 4 drag:0.05,0.6,0.0,200,575,205,820; shot 49; close
