open() { sc notify sheet 336; sleep 1.5; }
sc launch app
open; shot 10-open
rec 11-slider-across 4 drag:0.1,1.2,0.3,100,575,330,575; shot 11-slider-across
rec 12-slider-diagonal 4 drag:0.1,1.2,0.3,330,575,200,760; shot 12-slider-diagonal
rec 13-slider-down 4 drag:0.1,0.8,0.3,200,575,205,820; shot 13-slider-down
rec 14-scroll-up 4 drag:0.05,0.5,0.0,60,800,60,600; shot 14-scroll-up
rec 15-scroll-back-past-top 5 drag:0.05,1.5,0.6,60,600,60,860; shot 15-scroll-back-past-top
sc notify sheetclose; sleep 1.5; open
rec 16-notebook-scroll 5 drag:0.05,0.6,0.0,200,200,200,450; shot 16-notebook-scroll
rec 17-drag-closes 4 drag:0.05,0.6,0.0,60,625,60,850; shot 17-drag-closes
open
rec 18-flick-closes 4 drag:0.02,0.15,0.0,60,625,60,760; shot 18-flick-closes
