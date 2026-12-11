; Museum-owned state above matrix scratch and below layer zero's KV. The
; game snapshots live words before giving the five model banks the low page.
LIVE_FINISHED = $7e3520
LIVE_PAIR = $7e3522
LIVE_END = $7e3524
LIVE_RENDER = $7e3526
LIVE_STACK = $7e3528
LIVE_IDS = $7e352a
LIVE_PROMPT = $7e3540
LIVE_GAME = $7e3580
LIVE_KIT = $7e35c0

.proc live_request
    .a16
    .i16
    lda a:TURN_ACTIVE
    beq :+
    inc a:TURN_CONFLICT
    rts
:
    ; The game chooses the eligible pair using only actually inspected
    ; objects. Neither model output nor vocabulary ID can alter SEEN.
    lda a:PICK
    cmp #1
    beq @cuts
    lda a:SEEN
    and #5
    cmp #5
    bne @cuts
    lda #1
    bra @start
@cuts:
    lda a:PICK
    bne :+
    jmp @unavailable
:
    lda a:SEEN
    and #6
    cmp #6
    beq :+
    jmp @unavailable
:
    lda #2
@start:
    sta f:LIVE_PAIR
    dec a
    asl
    tax
    lda prompt_offsets,x
    tax
    lda prompts,x
    sta a:$1f4e
    inc a
    sta f:LIVE_END
    ; Full prompt followed by two constrained predictions. The second
    ; prediction needs one extra forward transition after the last prompt.
    ldy #0
@prefix:
    lda prompts+2,x
    phx
    tyx
    sta f:LIVE_PROMPT,x
    plx
    inx
    inx
    iny
    iny
    cpy #32
    bne @prefix
    lda #1
    sta f:LIVE_RENDER
    lda #0
    sta f:LIVE_FINISHED
    jsr paint
    ldx #0
@snapshot:
    lda a:$0040,x
    sta f:LIVE_GAME,x
    inx
    inx
    cpx #48
    bne @snapshot
    ldx #0
@kit:
    lda a:$1200,x
    sta f:LIVE_KIT,x
    inx
    inx
    cpx #28
    bne @kit
    tsc
    sta f:LIVE_STACK
    stz a:$1f46
    stz a:$1f4a
    stz a:$0004
    lda #1
    sta a:$1f48
    lda #$ffff
    sta a:$1f4c
    lda #$0080
    sta f:$7e3204
    lda #$2100
    tcd
    sep #$20
    .a8
    lda #$81
    sta NMITIMEN
    jml f:$808000
@unavailable:
    .a16
    lda #4
    sta f:LIVE_RENDER
    rts
.endproc

; Called after normalization and all 512 classifier rows. Select a legal
; word from the native logits. Ties keep the first token in ROM order.
.proc live_choose
    .a16
    .i16
    phb
    phk
    plb
    lda a:$1f46
    inc a
    cmp a:$1f4e
    bcc @leave
    ldx #0
    cmp a:$1f4e
    beq @read
    ldx #4
@read:
    lda live_vocab,x
    asl
    tay
    lda a:$1800,y
    sta f:$7e3530,x
    eor #$8000
    sta a:$1c02
    lda live_vocab+2,x
    asl
    tay
    lda a:$1800,y
    sta f:$7e3532,x
    eor #$8000
    cmp a:$1c02
    beq @first
    bcc @first
    lda live_vocab+2,x
    bra @emit
@first:
    lda live_vocab,x
@emit:
    sta a:$1c00
    pha
    txa
    lsr
    tax
    pla
    sta f:LIVE_IDS,x
@leave:
    plb
    rtl
.endproc

live_cancel:
    rep #$30
    .a16
    .i16
    lda #3
    bra live_restore
live_done:
    rep #$30
    .a16
    .i16
    lda f:LIVE_PAIR
    sta f:VISIT_PAIR
    lda f:LIVE_IDS
    sta f:VISIT_IDS
    lda f:LIVE_IDS+2
    sta f:VISIT_IDS+2
    lda #2
live_restore:
    sta f:LIVE_RENDER
    sep #$20
    .a8
    lda #1
    sta NMITIMEN
    rep #$30
    .a16
    .i16
    phk
    plb
    lda f:LIVE_STACK
    tcs
    lda #$1200
    tcd
    ldx #0
@game:
    lda f:LIVE_GAME,x
    sta a:$0040,x
    inx
    inx
    cpx #48
    bne @game
    ldx #0
@kit:
    lda f:LIVE_KIT,x
    sta a:$1200,x
    inx
    inx
    cpx #28
    bne @kit
    lda a:$4218
    sta a:LAST_PAD
    lda #1
    sta a:READY
    jsr paint
    lda f:LIVE_RENDER
    sta f:LIVE_FINISHED
    rts

.proc live_caption
    .a16
    .i16
    cmp #2
    beq @words
    ldx #working
    cmp #1
    beq @print
    ldx #stopped
    cmp #3
    beq @print
    ldx #no_pair
@print:
    ldy #22*64+4
    jmp text
@words:
    say 22, model_label
    lda f:LIVE_IDS
    jsr live_subject
    lda f:LIVE_IDS+2
    jsr live_verb
    lda f:LIVE_PAIR
    jmp live_suffix
.endproc
.proc live_subject
    .a16
    ldx #first_word
    cmp live_vocab
    beq :+
    ldx #second_word
:
    jmp text
.endproc
.proc live_verb
    .a16
    ldx #third_word
    cmp live_vocab+4
    beq :+
    ldx #fourth_word
:
    jmp text
.endproc
.proc live_suffix
    .a16
    ldx #gull_end
    cmp #1
    beq :+
    ldx #cuts_end
:
    jmp text
.endproc
working: .asciiz "CURATOR THINKING  B CANCEL"
stopped: .asciiz "LIVE TURN STOPPED"
no_pair: .asciiz "INSPECT A MATCHING PAIR"
model_label: .asciiz "LIVE  "
first_word: .asciiz "I "
second_word: .asciiz "WE "
third_word: .asciiz "SAW "
fourth_word: .asciiz "NAMED "
gull_end: .asciiz "THE GULL"
cuts_end: .asciiz "THE TWIN CUTS"
prompt_offsets: .word 0,34
.byte "MUSEUM-LIVE-PROMPTS",0
prompts: .res 68
live_vocab: .res 8
model_identity: .res 32
