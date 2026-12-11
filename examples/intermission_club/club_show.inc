; A seated row and a standing row share the stage with the emcee. Poses
; use separate native 16x16 OBJ patterns. Hat, elbow and feet move together.
.proc audience
    .a16
    stz a:POSE
    lda a:PHASE
    cmp #3
    bne @pause
    lda a:HIT
    beq @slump
    lda a:FRAME
    lsr
    lsr
    lsr
    and #1
    inc a
    bra @store
@slump:
    lda #3
    bra @store
@pause:
    cmp #1
    bcc @ready
    cmp #3
    bcs @ready
    lda a:WAITING
    beq @ready
    lda #1
@store:
    sta a:POSE
@ready:
    sep #$20
    .a8
    stz OAMADDL
    stz OAMADDH
    rep #$20
    .a16
    lda #$30
    sta a:OBJ_ATTR
    lda #121
    sta a:OBJ_X
    lda #82
    sta a:OBJ_Y
    lda a:POSE
    and #1
    asl
    clc
    adc #8
    sta a:OBJ_TILE
    jsr actor
    ldx #0
@crowd:
    txa
    bit #2
    beq :+
    lda #$72               ; turn to the aisle, second costume palette
    bra @costume
:
    lda #$30
@costume:
    sta a:OBJ_ATTR
    lda seats,x
    and #255
    sta a:OBJ_X
    lda seats+1,x
    and #255
    sta a:OBJ_Y
    lda a:POSE
    cmp #2
    bne :+
    dec a:OBJ_Y
    dec a:OBJ_Y
:
    asl
    sta a:OBJ_TILE
    jsr actor
    inx
    inx
    cpx #20
    bne @crowd
    rts
actor:
    sep #$20
    .a8
    lda a:OBJ_X
    sta a:$2104
    lda a:OBJ_Y
    sta a:$2104
    lda a:OBJ_TILE
    sta a:$2104
    lda a:OBJ_ATTR
    sta a:$2104
    rep #$20
    .a16
    rts
seats: .byte 20,131,46,123,71,136,90,120,108,134,140,126,163,135,181,118,204,132,227,121
.endproc
.proc captions
    .a16
    ldx #0
@erase:
    stz a:MAP,x
    inx
    inx
    cpx #576
    bne @erase
    ldy #4
    lda a:ROOM
    asl
    tax
    lda titles,x
    jsr line
    lda a:PHASE
.ifdef CLUB_GAME
    cmp #5
    bne :+
    lda #club_working
    jsr main_line
.ifdef CLUB_LONG
    ; The meter has its own row. Both key lines form one block below it.
    lda #club_meter
    jsr sub_line
    lda #club_wait_buttons
    ldy #6*64+4
    jsr line
.else
    lda #club_wait_buttons
    jsr sub_line
.endif
    lda #club_door
    jmp @hint
:
.endif
    cmp #4
    beq @list
    lda a:ROOM
    asl
    ora a:PREMISE
    asl
    tax
    lda a:PHASE
    bne :+
    jmp @opening
:
    cmp #1
    bne :+
    jmp @setup
:
    cmp #2
    bne :+
    jmp @tag
:
    lda a:HIT
    beq @flat
    lda payoffs,x
    jsr main_line
    lda #encore
    bra @end
@flat:
    lda #flat
    jsr main_line
    lda #folds
@end:
    jsr sub_line
    lda a:FILED
    beq :+
    lda #filed
    jmp @hint
:
    lda #save
    jmp @hint
@list:
    ldx a:PAGE
    lda a:HISTORY,x
    and #255
    beq @no_cards
    dec a
    pha
    lsr
    sta a:OBJ_COLOR
    lda a:ROOM
    asl
    ora a:OBJ_COLOR
    asl
    tax
    lda names,x
    jsr main_line
    jsr page_title
    pla
    and #1
    beq @missed
    lda #encore
    bra @receipt
@missed:
    lda #folds
@receipt:
.ifdef CLUB_GAME
    pha
    jsr filed_tag
    beq @plain_receipt
    ; A stored tag takes row five. The receipt joins the name above it.
    ldy #5*64+4
    jsr line
    pla
    ldy #3*64+4
    jsr line
    jsr filed_count
    cmp #2
    lda #club_book_keys
    bcs :+
    lda #club_one_keys
:
    jmp @hint
@plain_receipt:
    pla
.endif
    jsr sub_line
    jsr filed_count
    cmp #2
    lda #read_keys
    bcs :+
    lda #back_keys
:
    jmp @hint
@no_cards:
    lda #empty
    jsr main_line
    lda #back_keys
    jmp @hint
@opening:
    lda names,x
    jsr main_line
    lda #choose
    jsr sub_line
    lda #doors
    jmp @hint
@setup:
    lda setups,x
    jsr main_line
    lda seconds,x
    jsr sub_line
    lda a:WAITING
    bne @hold
.ifdef CLUB_GAME
    lda #club_offer
.else
    lda #next
.endif
    jmp @hint
@tag:
.ifdef CLUB_GAME
    lda f:$7e3520
    cmp #2
    bne :+
    lda f:$7e364a
    bra @print_tag
:
.endif
    lda tags,x
.ifdef CLUB_GAME
@print_tag:
.endif
    jsr main_line
    ; Pointers mark the callback as a menu. No callback is chosen at first.
    lda #pick_left
    jsr sub_line
    lda #which
    ldx a:CHOICE
    cpx #2
    bcs :+
    lda a:ROOM
    asl
    ora a:CHOICE
    asl
    tax
    lda options,x
:
    jsr line
    lda #pick_right
    jsr line
    lda a:WAITING
    beq @answer
@hold:
    lda a:EARLY
    beq :+
    lda #shush
    jmp @hint
:
    lda #pause
    jmp @hint
@answer:
    lda #keys
@hint:
    ldy #7*64+4
    jsr line
    lda #1
    sta a:DIRTY
    rts
main_line:
    ldy #2*64+4
    bra line
sub_line:
    ldy #4*64+4
line:
    phx
    tax
@chars:
    lda a:0,x
    and #255
    beq @done
    cmp #32
    bne :+
    lda #64
:
    sec
    sbc #64
    sta a:MAP,y
    iny
    iny
    inx
    bra @chars
@done:
    plx
    rts
; Row zero names the room and the page, such as MATINEE   SET TWO OF THREE.
; At 24 or more letters it covers either room title.
page_title:
    ldy #4
    lda a:ROOM
    asl
    tax
    lda rooms,x
    jsr line
    lda #set_word
    jsr line
    lda a:PAGE
    asl
    tax
    lda ordinals,x
    jsr line
    lda #of_word
    jsr line
    jsr filed_count
    dec a
    asl
    tax
    lda ordinals,x
    jmp line
; Filed sets are contiguous from page zero.
filed_count:
    ldx #0
@count:
    lda a:HISTORY,x
    and #255
    beq @counted
    inx
    cpx #3
    bne @count
@counted:
    txa
    rts
titles: .addr family,late
names: .addr snail,moth,train,clock
setups: .addr s0,s1,s2,s3
seconds: .addr h0,h1,h2,h3
tags: .addr t0,t1,t2,t3
options: .addr o0,o1,o2,o3
payoffs: .addr p0,p1,p2,p3
family: .asciiz "MATINEE AT ACORN HALL"
late: .asciiz "LAST TRAIN CABARET"
snail: .asciiz "THE SNAIL POSTMAN"
moth: .asciiz "THE MOTH USHER"
train: .asciiz "THE UNACCOMPANIED SUITCASE"
clock: .asciiz "THE CLOCK ON STRIKE"
s0: .asciiz "WE HIRED A SNAIL FOR MAIL"
h0: .asciiz "HE BRINGS HIS OWN ENVELOPE"
s1: .asciiz "WE HIRED A MOTH AS AN USHER"
h1: .asciiz "ONE RULE   FIND YOUR SEAT"
s2: .asciiz "MY SUITCASE BOUGHT A TICKET"
h2: .asciiz "JUST THE ONE IT SAID"
s3: .asciiz "OUR CLOCK ASKED FOR A RAISE"
h3: .asciiz "I OFFERED IT OVERTIME"
t0: .asciiz "EXPRESS COSTS A LETTUCE LEAF"
t1: .asciiz "ALL THE SEATS ARE EMPTY"
t2: .asciiz "THE PORTER ASKED WHO PACKED"
t3: .asciiz "IT TOOK THE AFTERNOON OFF"
o0: .asciiz "CALL BACK THE SNAIL"
o1: .asciiz "CALL BACK THE MOTH"
o2: .asciiz "CALL BACK THE SUITCASE"
o3: .asciiz "CALL BACK THE CLOCK"
p0: .asciiz "HE ATE THE EXPRESS LANE"
p1: .asciiz "EVERY FRONT ROW LAMP IS FULL"
p2: .asciiz "I WAS ITS EMOTIONAL BAGGAGE"
p3: .asciiz "THE MINUTES WALKED OUT TOO"
flat: .asciiz "THAT WAS THE OTHER SET"
folds: .asciiz "ONE CHAIR FOLDS ITSELF"
encore: .asciiz "THE BACK ROW WANTS AN ENCORE"
save: .asciiz "START FILE   A ANOTHER SET"
filed: .asciiz "FILED   A AGAIN   X SET LIST"
choose: .asciiz "LR PICK A PREMISE   A OPEN"
doors: .asciiz "SELECT ROOM   X SET LIST"
read_keys: .byte "LR PAGES   "
back_keys: .asciiz "B BACK TO STAGE"
rooms: .addr matinee,cabaret
matinee: .asciiz "MATINEE"
cabaret: .asciiz "CABARET"
set_word: .asciiz "   SET "
of_word: .asciiz " OF "
ordinals: .addr one,two,three
one: .asciiz "ONE"
two: .asciiz "TWO"
three: .asciiz "THREE"
; Text codes 91 and 93 draw the left and right menu pointers.
pick_left: .asciiz "[ "
pick_right: .asciiz " ]"
which: .asciiz "PICK A CALLBACK"
empty: .asciiz "NO FILED SETS IN THIS ROOM"
next: .asciiz "A DELIVER THE TAG   B FOLD"
pause: .asciiz "LET THE ROOM BREATHE"
shush: .asciiz "WAIT   WATCH THE FRONT ROW"
keys: .asciiz "LR CHOOSE CALLBACK   A LAND"
.endproc
