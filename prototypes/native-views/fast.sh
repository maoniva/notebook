f=""; for i in 1 2 3 4 5; do f="$f timeddrag:0.03,0.25,0.3,200,620,200,440 wait:1.5 timeddrag:0.03,0.167,0.3,200,400,200,650 wait:1.5 timeddrag:0.03,0.25,0.3,200,560,200,485 wait:1.5"; done
for i in 1 2; do for how in off on; do run fast-$how-$i "CONTEST=$how CLAIM=8" maybe:Continue $f; done; done
at="CONTROL_AT=130,103,252,34 SLIDER=27,781,348,35 FIX=1"
open="maybe:Continue timeddrag:0.02,0.15,0,330,128,30,128 wait:1.5 tap:315,803 wait:2.2"
run more-contest "$at CONTEST=on RULES=contest" $open tap:250,660 wait:0.8 timeddrag:0.05,0.4,0.3,290,660,170,660 wait:0.8 timeddrag:0.05,0.4,0.3,170,660,340,660 wait:0.8 timeddrag:0.05,0.3,0.3,60,640,60,610 wait:2 pic:up timeddrag:0.05,0.3,0.3,250,630,250,700 wait:2 pic:down
