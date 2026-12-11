; One cosmetic action. Its two names are ROM data. The game alone chooses
; the legal action domain and a second Y edge is required to commit.
PIN_OFFER = $7e3570
PIN_KEPT = $7e3572
PIN_EPOCH = $7e3574
PIN_BOARD = $7e3576

.proc pin_cancel
    .a16
    lda #0
    sta f:PIN_OFFER
    sta f:PIN_EPOCH
    sta f:PIN_BOARD
    rts
.endproc

.proc pin_press
    .a16
    .i16
    lda f:PIN_OFFER
    beq @new
    cmp #3
    bcs @clear
    lda f:PIN_EPOCH
    cmp z:RT_EPOCH
    bne @clear
    lda f:PIN_BOARD
    cmp z:BOARD
    bne @clear
    lda f:PIN_OFFER
    sta f:PIN_KEPT
@clear:
    jmp pin_cancel
@new:
    ldx z:BOARD
    cpx #2
    bcs @clear
    lda sources,x
    and #255
    cmp z:BOARD
    bne @clear
    lda bits,x
    and #255
    and z:SEEN
    beq @clear
.ifdef NOTICE_GAME
    lda f:LIVE_FINISHED
    beq @authored
    cmp #2
    bne @clear
    lda f:LIVE_PAIR
    cmp z:BOARD
    bne @clear
    lda f:LIVE_IDS
    cmp live_vocab
    beq :+
    cmp live_vocab+2
    bne @clear
:
    lda f:LIVE_IDS+2
    cmp live_vocab+4
    beq @sighting
    cmp live_vocab+6
    bne @clear
    lda #2
    bra @offer
@sighting:
    lda #1
    bra @offer
.endif
@authored:
    lda z:CHOICE
    beq @clear
    txa
    inc a
@offer:
.ifdef FORGED_PIN
    lda #3
.endif
    cmp #1
    bcc @reject
    cmp #3
    bcs @reject
    sta f:PIN_OFFER
    lda z:RT_EPOCH
    sta f:PIN_EPOCH
    lda z:BOARD
    sta f:PIN_BOARD
    rts
@reject:
    jmp pin_cancel
.endproc

.proc pin_render
    .a16
    .i16
    lda f:PIN_OFFER
    ldy #offered
    cmp #0
    bne @write
    lda f:PIN_KEPT
    beq @done
    ldy #kept
@write:
    cmp #3
    bcs @done
    pha
    ldx #22*64+4
    jsr write_line
    pla
    ldy #pin_labels
    cmp #1
    beq :+
    ldy #pin_labels+17
:
    jsr write_line
@done:
    rts
offered: .asciiz "OFFER   "
kept: .asciiz "PINNED  "
.endproc
pin_hint: .asciiz "Y OFFER OR KEEP   B FOLD"
.byte "NOTICE-PIN-LABELS",0
pin_labels: .res 34
