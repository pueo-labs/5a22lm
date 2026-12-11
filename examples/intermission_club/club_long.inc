; Five consecutive classifier decisions. Values are signed integer logits,
; with the lower-indexed candidate winning ties. The next forward step
; actually consumes every selected ID except the displayed fifth piece.
LONG_SCORES=$7e3600
LONG_IDS=$7e3620
LONG_COUNT=$7e3698
LONG_DRAWN=$7e369a
LONG_WORDS=$7e3680
LONG_HISTORY=$7e36d0
LONG_PAGE=$7e36e0
LONG_TEXT=$0760
TEXT_END=$007a
WORD_OFF=$007c
ROOM_WORDS=$007e
.proc prepare_long
    .a16
    lda a:ROOM
    beq :+
    ldy #late_tail
    bra @copy
:
    ldy #family_tail
@copy:
    ldx #0
@pair:
    lda a:0,y
    sta f:LONG_WORDS+8,x
    iny
    iny
    inx
    inx
    cpx #12
    bne @pair
    ldy #family_context+68
    lda a:ROOM
    beq :+
    ldy #late_context+68
:
    ldx #0
@head:
    lda a:0,y
    sta f:LONG_WORDS,x
    iny
    iny
    inx
    inx
    cpx #8
    bne @head
.endproc
.proc clear_long_ids
    .a16
    lda #0
    sta f:LONG_COUNT
    sta f:LONG_DRAWN
    ldx #8
@clear:
    sta f:LONG_IDS,x
    dex
    dex
    bpl @clear
    rts
.endproc
.proc live_choose
    .a16
    .i16
    phb
    phk
    plb
    lda a:$1f46
    inc a
    sec
    sbc a:$1f4e
    bcc @exit
    asl
    asl
    tax
    lda f:LONG_WORDS,x
    asl
    tay
    lda a:$1800,y
    sta f:LONG_SCORES,x
    eor #$8000
    sta a:$1c02
    lda f:LONG_WORDS+2,x
    asl
    tay
    lda a:$1800,y
    sta f:LONG_SCORES+2,x
    eor #$8000
    cmp a:$1c02
    beq @first
    bcc @first
    lda f:LONG_WORDS+2,x
    bra @chosen
@first:
    lda f:LONG_WORDS,x
@chosen:
    sta a:$1c00
    pha
    txa
    lsr
    tax
    pla
    sta f:LONG_IDS,x
    pha
    txa
    lsr
    inc a
    sta f:LONG_COUNT
    pla
    cpx #4
    bcs @exit
    sta f:LIVE_IDS,x
@exit:
    plb
    rtl
.endproc
.proc format_live_long
    .a16
    lda #0
    sta a:TEXT_END
    sta a:WORD_OFF
    lda a:ROOM
    beq :+
    lda #20
:
    sta a:ROOM_WORDS
@word:
    lda a:WORD_OFF
    asl
    tax
    lda f:LONG_IDS,x
    pha
    txa
    asl
    tax
    pla
    cmp f:LONG_WORDS+2,x
    bne :+
    inx
    inx
:
    txa
    clc
    adc a:ROOM_WORDS
    tax
    lda spellings,x
    tax
    ldy a:TEXT_END
@letter:
    lda a:0,x
    and #255
    beq @separator
    sta a:LONG_TEXT,y
    iny
    inx
    bra @letter
@separator:
    inc a:WORD_OFF
    lda a:WORD_OFF
    cmp #5
    beq @done
    lda #32
    sta a:LONG_TEXT,y
    iny
    sty a:TEXT_END
    bra @word
@done:
    lda #0
    sta a:LONG_TEXT,y
    lda #LONG_TEXT
    rts
.endproc
club_meter: .asciiz "WORDS"
spellings:
.addr big,little,snail,moth,had,saw,his,her,mom,friend
.addr the,one,bag,clock,said,named,article,that,day,time
big: .asciiz "BIG"
little: .asciiz "LITTLE"
snail: .asciiz "SNAIL"
moth: .asciiz "MOTH"
had: .asciiz "HAD"
saw: .asciiz "SAW"
his: .asciiz "HIS"
her: .asciiz "HER"
mom: .asciiz "MOM"
friend: .asciiz "FRIEND"
the: .asciiz "THE"
one: .asciiz "ONE"
bag: .asciiz "BAG"
clock: .asciiz "CLOCK"
said: .asciiz "SAID"
named: .asciiz "NAMED"
article: .asciiz "THE"
that: .asciiz "THAT"
day: .asciiz "DAY"
time: .asciiz "TIME"
.byte "CLUB-LONG-FAMILY",0
family_tail: .res 12
.byte "CLUB-LONG-LATE",0
late_tail: .res 12
