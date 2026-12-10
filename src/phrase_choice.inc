; Score five trusted six-piece actions. A branch writes KV only after the
; prompt. Resetting the causal position makes previous branch slots invisible.
PHRASE_LOGITS = $1800
PHRASE_WORK = $0800
.include "phrase_logp.inc"
PHRASE_BASE = $7e3400
P_OFFSET = $7e3810
P_INDEX = $7e3812
P_SUM = $7e3814
P_BEST = $7e3818
P_INDEX_BEST = $7e381c
P_GAP = $7e381e
P_FIRST = $7e3820
P_COUNT = $7e3822
P_TERMS = $7e3840
P_SUMS = $7e3880
.proc score_action
    .a16
    .i16
    lda a:SEQ_POS
    inc a
    cmp a:SEQ_PREFIX_LEN
    bne @score
    lda a:$1c04
    sta f:P_FIRST
    sta f:P_INDEX_BEST
    lda a:$1c0a
    sta f:P_GAP
    lda #0
    sta f:P_COUNT
    lda a:$1c0c
    bne @complete_fast
    lda #$ffff
    sta f:P_BEST
    sta f:P_BEST+2
    lda #0
    sta f:P_INDEX
    sta f:P_OFFSET
    sta f:P_SUM
    sta f:P_SUM+2
    bra @score
@complete_fast:
    jmp @complete
@score:
    ; All legal station phrases start with the same tokenizer space piece.
    ; Retain its classifier row once, after that shared forward completes.
    lda f:P_COUNT
    cmp #1
    bne @term
    ldx #0
@save:
    lda a:PHRASE_LOGITS,x
    sta f:PHRASE_BASE,x
    inx
    inx
    cpx #1024
    bne @save
@term:
    lda f:P_COUNT
    asl a
    tax
    lda a:phrase_ids,x
    asl a
    tax
    jsr phrase_logp
    pha
    lda f:P_COUNT
    asl a
    tax
    pla
    sta f:P_TERMS,x
    eor #$ffff
    inc a
    clc
    adc f:P_SUM
    sta f:P_SUM
    lda f:P_SUM+2
    adc #0
    sta f:P_SUM+2
    lda f:P_COUNT
    inc a
    sta f:P_COUNT
    lda f:P_OFFSET
    inc a
    sta f:P_OFFSET
    cmp #6
    beq @candidate_done
    lda f:P_COUNT
    dec a
    asl a
    tax
    lda a:phrase_ids,x
    sta a:SEQ_TOKEN
    inc a:SEQ_POS
    sec
    rts
@candidate_done:
    lda f:P_INDEX
    asl a
    asl a
    tax
    lda f:P_SUM+2
    sta f:P_SUMS+2,x
    lda f:P_SUM
    sta f:P_SUMS,x
    lda f:P_SUM+2
    cmp f:P_BEST+2
    bcc @better
    bne @next_candidate
    lda f:P_SUM
    cmp f:P_BEST
    bcs @next_candidate
@better:
    lda f:P_SUM
    sta f:P_BEST
    lda f:P_SUM+2
    sta f:P_BEST+2
    lda f:P_INDEX
    sta f:P_INDEX_BEST
@next_candidate:
    lda f:P_INDEX
    inc a
    sta f:P_INDEX
    cmp #5
    beq @complete
    ; Reuse the first term and the position immediately after that piece.
    ; No other candidate may overwrite its KV slot.
    lda f:P_COUNT
    asl a
    tax
    lda f:P_TERMS
    sta f:P_TERMS,x
    eor #$ffff
    inc a
    sta f:P_SUM
    lda #0
    sta f:P_SUM+2
    lda #1
    sta f:P_OFFSET
    lda f:P_COUNT
    inc a
    sta f:P_COUNT
    ldx #0
@load:
    lda f:PHRASE_BASE,x
    sta a:PHRASE_LOGITS,x
    inx
    inx
    cpx #1024
    bne @load
    lda a:SEQ_PREFIX_LEN
    sta a:SEQ_POS
    jmp @score
@complete:
    clc
    rts
.endproc
.byte "TOKENS4SNES-ACTION-SCORES",0
phrase_ids: .res 60
phrase_correction: .res 890
