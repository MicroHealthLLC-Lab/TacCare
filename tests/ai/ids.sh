#!/bin/sh
# Made-up cards and dog tags for testing ID reading. Invented names. Numbers start with 0, which no DoD ID does.
# sh tests/ai/ids.sh <folder>
set -e; D=$1; mkdir -p "$D"; : > "$D/truth.tsv"
S=/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf; B=/usr/share/fonts/liberation-sans-fonts/LiberationSans-Bold.ttf; M=/usr/share/fonts/google-noto/NotoSansMono-CondensedMedium.ttf
# name | last | first | number | blood | lines | angle | blur | ink | metal
tag() { magick -size 1000x580 xc:"#4d4a42" -fill "${10}" -draw "roundrectangle 10,10 990,570 130,130" -font "$M" -pointsize 78 -kerning 5 -fill "$9" -stroke none -gravity northwest -interline-spacing 4 -annotate +90+60 "$(printf "$6")" -attenuate .35 +noise Gaussian -rotate "$7" -bordercolor '#4d4a42' -border 60 -blur 0x"$8" -resize 1400x -quality 82 "$D/$1.jpg"; printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$4" "$5" "$(printf "$6" | tr '\n' '|')" >> "$D/truth.tsv"; }
tag tag1 HOLLOWAY-PIKE JORDAN 0483920175 O+ 'HOLLOWAY-PIKE\nJORDAN R\n0483920175\nO POS\nNO PREFERENCE' 3 1 '#5b5c5e' '#b9babc'
tag tag2 BRACKEN CASEY 0716254839 A- 'BRACKEN\nCASEY L\n0716254839\nA NEG\nCATHOLIC' -6 2 '#707174' '#b4b5b8'
tag tag3 VELARDE ALEX 0103 B+ 'VELARDE ALEX M\n000 00 0103\nB POS\nBAPTIST' 2 1 '#66676a' '#c2c3c5'
tag tag4 OSTROM MORGAN 0295831746 AB+ 'OSTROM\nMORGAN\n0295831746 USMC\nAB POS\nPAGAN' -2 2.5 '#7b7c7f' '#b0b1b4'
tag tag5 FENWICK RILEY 0638172954 O- 'FENWICK, RILEY J\n0638172954\nO NEG\nLUTHERAN' 8 1 '#4b4c4e' '#a9aaad'
tag tag6 TILLERY TAYLOR 0157493826 A+ 'TILLERY\nTAYLOR Q\n0157493826\nA POS\nNKDA\nJEDI' 0 2 '#85868a' '#b6b7ba'
tag tag7 MARCH SAM 0824619357 '' 'MARCH\nSAM\nDOD ID 0824619357\nALLERGY PENICILLIN' 4 1.5 '#5f6063' '#bcbdbf'
tag tag8 DUNMORE JAMIE 0108 O+ 'DUNMORE\nJAMIE T\n000-00-0108\nO POS\nMETHODIST' -10 2 '#6d6e71' '#b2b3b6'
card() { magick -size 1000x630 gradient:"${10}"-white -font "$B" -fill '#223' -pointsize 34 -gravity northwest -annotate +40+26 'TRAINING SAMPLE - NOT A REAL CARD' -font "$S" -pointsize 44 -fill "$9" -interline-spacing 12 -annotate +330+110 "$(printf "$6")" -fill '#99a' -draw 'rectangle 40,110 290,430' -rotate "$7" -bordercolor '#54504a' -border 50 -blur 0x"$8" -resize 1400x -quality 82 "$D/$1.jpg"; printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$2" "$3" "$4" "$5" "$(printf "$6" | tr '\n' '|')" >> "$D/truth.tsv"; }
card card1 KESTREL DREW 0361948275 A+ 'Name\nKESTREL, DREW K\nRank\nSGT\nDoD ID Number\n0361948275\nBlood Type\nA+' 2 1 '#222' '#d8e2ee'
card card2 ABARA AVERY 0972615384 '' 'ABARA\nAVERY\nPay grade E5\nArmy\nDoD ID 0972615384\nExpires 2028JAN01' -4 2 '#333' '#e6e0d2'
card card3 LINDQVIST QUINN 0548273619 B- 'Surname: LINDQVIST\nGiven name: QUINN\nService: Marine Corps\nID no. 0548273619\nBlood: B NEG\nSex: F' 5 1.5 '#444' '#d6e8dc'
card card4 SANTOS-REYES ROWAN 0193764852 O+ 'ROWAN A. SANTOS-REYES\nStaff Sergeant\nUS Air Force\nDoD ID 0193764852\nBlood type O POS' 0 2 '#333' '#e8d9d9'
card card5 WHITLOCK SKYLER 0465182937 AB- 'LAST WHITLOCK\nFIRST SKYLER\nMI P\nEDIPI 0465182937\nBLOOD AB NEG\nALLERGIES: SULFA' -3 1 '#222' '#dcdcf0'
card card6 PHAM KAI 0687429513 '' 'NATO ID CARD\nName PHAM\nForename KAI\nRank OF-2\nNumber 0687429513' 9 2 '#333' '#d8eef0'
