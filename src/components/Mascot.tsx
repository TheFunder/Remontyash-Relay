export function Mascot({ enabled }: { enabled: boolean; paused?: boolean }) {
  if (!enabled) return null;

  return (
    <img
      className="mascot"
      src="/rem.png"
      alt=""
      draggable={false}
      style={{
        height: 76,
        width: "auto",
        maxWidth: "none",
        left: "50%",
        bottom: "56%",
        transform: "translateX(-50%)",
      }}
    />
  );
}
