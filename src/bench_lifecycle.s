.p816
.smart
.segment "CODE"
RT_FRAGMENT_CAP = 8
.include "story_runtime.inc"
.proc rt_advance
    .a16
    lda a:$0020
    beq @normal
    cmp #1
    beq @cancel
    cmp #3
    bne @oversize
    sta z:RT_CANCEL_REQ
    bra @oversize
@cancel:
    sta z:RT_CANCEL_REQ
    bra @normal
@oversize:
    lda #(RT_FRAGMENT_CAP+1)
    sec
    rts
@normal:
    lda #5
    clc
    rts
.endproc

.macro capture
    ldx a:$0018
    sta a:$0400,x
    inx
    inx
    stx a:$0018
.endmacro
.macro carry_result
    pha
    lda #0
    rol a
    capture
    pla
.endmacro

.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    phk
    plb
    stz a:$0010
    stz a:$0018
    stz a:$0020
.ifdef ALT_PAGE
    lda #$1200
.else
    lda #$0600
.endif
    tcd
    lda #$babe
    sta z:$1c
    stz z:RT_STATE
    jsr rt_begin_job
    carry_result
    capture
    lda z:RT_STATE
    capture
    lda #1
    jsr rt_init
    stz z:RT_PROMPT_LEN
    lda #2
    sta z:RT_OUTPUT_LIMIT
    jsr rt_begin_job
    carry_result
    capture
    lda z:RT_STATE
    capture
    lda #255
    sta z:RT_PROMPT_LEN
    jsr rt_begin_job
    carry_result
    capture
    lda z:RT_STATE
    capture
    lda #2
    sta z:RT_PROMPT_LEN
    lda #$1234
    sta z:RT_PROMPT_ADDR
    stz z:RT_PROMPT_BANK
    jsr rt_begin_job
    carry_result
    capture
    stz z:RT_PROMPT_ADDR
    stz z:RT_PROMPT_LEN
    jsr rt_begin_job
    carry_result
    capture
    lda z:RT_ACTIVE_ADDR
    and #255
    capture
    lda z:RT_ACTIVE_LEN
    capture
    lda z:RT_STATE
    capture
    jsr rt_step
    lda #9
    jsr rt_get_fragment
    capture
    lda z:RT_EPOCH
    jsr rt_get_fragment
    capture
    lda z:RT_EPOCH
    jsr rt_get_fragment
    capture
    jsr rt_step
    jsr rt_cancel
    lda z:RT_EPOCH
    jsr rt_get_fragment
    capture
    lda #1
    sta z:RT_PROMPT_LEN
    lda #255
    sta z:RT_OUTPUT_LIMIT
    ldy #255
@wrap:
    jsr rt_begin_job
    bcc :+
    jmp @fail
:
    dey
    beq @wrapped
    jsr rt_cancel
    bra @wrap
@wrapped:
    lda z:RT_EPOCH
    capture
    lda z:RT_STATE
    capture
    ; The new caller must not consume a previous epoch after wrap.
    lda #255
    jsr rt_get_fragment
    bne @fail
    ; A cancellation delivered inside the backend invalidates that fragment.
    lda #1
    sta a:$0020
    jsr rt_step
    cmp #RT_CANCELLED
    bne @fail
    lda z:RT_FRAGMENT_LEN
    bne @fail
    lda z:RT_GENERATED
    bne @fail
    ; Cancellation also wins if the abandoned result reports a bad length.
    jsr rt_begin_job
    bcs @fail
    lda #3
    sta a:$0020
    jsr rt_step
    cmp #RT_CANCELLED
    bne @fail
    lda z:RT_GENERATED
    bne @fail
    lda z:RT_FRAGMENT_LEN
    bne @fail
    ; An addition wrapping at 65536 must never pass the 256-token admission.
    lda #$ffff
    sta z:RT_PROMPT_LEN
    jsr rt_begin_job
    bcc @fail
    cmp #4
    bne @fail
    lda #1
    sta z:RT_PROMPT_LEN
    sta z:RT_OUTPUT_LIMIT
    jsr rt_begin_job
    bcs @fail
    lda #2
    sta a:$0020
    jsr rt_step
    cmp #RT_ERROR
    bne @fail
    lda z:RT_FRAGMENT_LEN
    bne @fail
    lda z:$1c
    cmp #$babe
    bne @fail
    lda #1
    sta a:$0010
@halt:
    bra @halt
@fail:
    lda #$ff
    sta a:$0010
    bra @halt
.endproc
rti_stub: rti
.byte "TOKENS4SNES-LIFECYCLE",0
.segment "HEADER"
.byte "STORY RUNTIME ABI    "
.byte $20,$00,$05,$00,$01,$00,$00
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
