export function fillView(canvas, width: number) {
	return { width, height: Math.round((width * canvas.clientHeight) / canvas.clientWidth), zoom: canvas.clientWidth / width };
}
