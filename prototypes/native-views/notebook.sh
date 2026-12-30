flicks=""; for i in 1 2 3; do flicks="$flicks timeddrag:0.03,0.25,0.3,200,620,200,470 wait:0.8 timeddrag:0.03,0.25,0.3,200,420,200,570 wait:0.8"; done
slow="timeddrag:0.2,1.6,0.2,200,560,200,520 wait:0.8 timeddrag:0.2,1.6,0.2,200,560,215,520 wait:0.8"
run scroll-off "CONTEST=off" maybe:Continue $flicks $slow
for claim in 6 8 10 12; do run scroll-on-$claim "CONTEST=on CLAIM=$claim" maybe:Continue $flicks $slow; done
